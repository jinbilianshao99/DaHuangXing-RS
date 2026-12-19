//! Loading, cross-reference validation and indexing of content definitions.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;

use dhx_model::character::Origin;
use dhx_model::command::SlotKind;
use thiserror::Error;

use crate::types::*;

#[derive(Debug, Error)]
pub enum ContentError {
    #[error("读取内容目录失败: {0}")]
    Io(String),
    #[error("解析 {file} 失败: {message}")]
    Parse { file: String, message: String },
    #[error("内容校验失败: {0}")]
    Validation(String),
}

#[derive(Debug, Clone)]
pub struct LoadReport {
    pub digest: String,
    pub skills: usize,
    pub items: usize,
    pub enemies: usize,
    pub quests: usize,
    pub maps: usize,
}

#[derive(Debug, Clone)]
pub struct ContentRegistry {
    pub digest: String,
    skills: Vec<SkillDef>,
    items: Vec<ItemDef>,
    enemies: Vec<EnemyDef>,
    quests: Vec<QuestDef>,
    maps: Vec<MapDef>,
    skill_idx: HashMap<String, usize>,
    item_idx: HashMap<String, usize>,
    enemy_idx: HashMap<String, usize>,
    quest_idx: HashMap<String, usize>,
    map_idx: HashMap<String, usize>,
    cultivation: CultivationRules,
    spirit_veins: Vec<dhx_model::SpiritVein>,
    quiet_spots: Vec<QuietSpotDef>,
}

const FILES: [&str; 6] = [
    "skills.toml",
    "items.toml",
    "enemies.toml",
    "quests.toml",
    "maps.toml",
    "cultivation.toml",
];

impl ContentRegistry {
    /// Load the five content files from a directory and validate everything.
    pub fn load_dir(dir: &Path) -> Result<Self, ContentError> {
        let mut sources = BTreeMap::new();
        for name in FILES {
            let path = dir.join(name);
            let text = std::fs::read_to_string(&path)
                .map_err(|e| ContentError::Io(format!("{}: {e}", path.display())))?;
            sources.insert(name.to_string(), text);
        }
        Self::from_sources(&sources)
    }

    /// Build a registry from in-memory sources (used by tests and fixtures).
    pub fn from_sources(sources: &BTreeMap<String, String>) -> Result<Self, ContentError> {
        let mut errors: Vec<String> = Vec::new();
        let skills: Vec<SkillDef> = parse_section::<SkillFile, _, _, _>(
            "skills.toml",
            sources,
            &mut errors,
            |f| f.skills,
            |f| f.schema_version,
        );
        let items: Vec<ItemDef> = parse_section::<ItemFile, _, _, _>(
            "items.toml",
            sources,
            &mut errors,
            |f| f.items,
            |f| f.schema_version,
        );
        let enemies: Vec<EnemyDef> = parse_section::<EnemyFile, _, _, _>(
            "enemies.toml",
            sources,
            &mut errors,
            |f| f.enemies,
            |f| f.schema_version,
        );
        let quests: Vec<QuestDef> = parse_section::<QuestFile, _, _, _>(
            "quests.toml",
            sources,
            &mut errors,
            |f| f.quests,
            |f| f.schema_version,
        );
        let maps: Vec<MapDef> = parse_section::<MapFile, _, _, _>(
            "maps.toml",
            sources,
            &mut errors,
            |f| f.maps,
            |f| f.schema_version,
        );

        let mut cultivation_rules = CultivationRules::default();
        let mut spirit_veins: Vec<dhx_model::SpiritVein> = Vec::new();
        let mut quiet_spots: Vec<QuietSpotDef> = Vec::new();
        if let Some(text) = sources.get("cultivation.toml") {
            match toml::from_str::<CultivationFile>(text) {
                Ok(f) => {
                    check_schema("cultivation.toml", f.schema_version, &mut errors);
                    cultivation_rules = f.rules;
                    spirit_veins = f.spirit_veins;
                    quiet_spots = f.quiet_spots;
                }
                Err(e) => errors.push(format!("cultivation.toml: TOML 解析失败: {e}")),
            }
        } else {
            errors.push("缺少内容文件 cultivation.toml".to_string());
        }

        let mut h = blake3::Hasher::new();
        for (name, text) in sources {
            h.update(name.as_bytes());
            h.update(&[0]);
            h.update(text.as_bytes());
            h.update(&[0]);
        }
        let digest = h.finalize().to_hex().to_string();

        let registry = Self {
            digest,
            skill_idx: index_of(&skills, |s| &s.id),
            item_idx: index_of(&items, |s| &s.id),
            enemy_idx: index_of(&enemies, |s| &s.id),
            quest_idx: index_of(&quests, |s| &s.id),
            map_idx: index_of(&maps, |s| &s.id),
            skills,
            items,
            enemies,
            quests,
            maps,
            cultivation: cultivation_rules,
            spirit_veins,
            quiet_spots,
        };
        registry.validate_into(&mut errors);
        if errors.is_empty() {
            Ok(registry)
        } else {
            Err(ContentError::Validation(errors.join("; ")))
        }
    }

    pub fn report(&self) -> LoadReport {
        LoadReport {
            digest: self.digest.clone(),
            skills: self.skills.len(),
            items: self.items.len(),
            enemies: self.enemies.len(),
            quests: self.quests.len(),
            maps: self.maps.len(),
        }
    }

    pub fn skills(&self) -> &[SkillDef] {
        &self.skills
    }

    pub fn items(&self) -> &[ItemDef] {
        &self.items
    }

    pub fn enemies(&self) -> &[EnemyDef] {
        &self.enemies
    }

    pub fn quests(&self) -> &[QuestDef] {
        &self.quests
    }

    pub fn maps(&self) -> &[MapDef] {
        &self.maps
    }

    pub fn skill(&self, id: &str) -> Option<&SkillDef> {
        self.skill_idx.get(id).map(|i| &self.skills[*i])
    }

    pub fn item(&self, id: &str) -> Option<&ItemDef> {
        self.item_idx.get(id).map(|i| &self.items[*i])
    }

    pub fn enemy(&self, id: &str) -> Option<&EnemyDef> {
        self.enemy_idx.get(id).map(|i| &self.enemies[*i])
    }

    pub fn quest(&self, id: &str) -> Option<&QuestDef> {
        self.quest_idx.get(id).map(|i| &self.quests[*i])
    }

    pub fn map(&self, id: &str) -> Option<&MapDef> {
        self.map_idx.get(id).map(|i| &self.maps[*i])
    }

    pub fn cultivation(&self) -> &CultivationRules {
        &self.cultivation
    }

    pub fn spirit_veins(&self) -> &[dhx_model::SpiritVein] {
        &self.spirit_veins
    }

    pub fn quiet_spots(&self) -> &[QuietSpotDef] {
        &self.quiet_spots
    }

    fn validate_into(&self, errors: &mut Vec<String>) {
        // ---- uniqueness and namespaces ----
        let mut seen: HashSet<&str> = HashSet::new();
        for (id, prefix) in self
            .skills
            .iter()
            .map(|d| (d.id.as_str(), "skill."))
            .chain(self.items.iter().map(|d| (d.id.as_str(), "item.")))
            .chain(self.enemies.iter().map(|d| (d.id.as_str(), "enemy.")))
            .chain(self.quests.iter().map(|d| (d.id.as_str(), "quest.")))
            .chain(self.maps.iter().map(|d| (d.id.as_str(), "map.")))
        {
            if !id.starts_with(prefix) {
                errors.push(format!("定义 ID `{id}` 必须以 `{prefix}` 开头"));
            }
            if !seen.insert(id) {
                errors.push(format!("重复的定义 ID `{id}`"));
            }
        }

        // ---- skills ----
        for s in &self.skills {
            if s.name.trim().is_empty() {
                errors.push(format!("技能 {} 缺少名称", s.id));
            }
            if s.hotkey.trim().is_empty() {
                errors.push(format!("技能 {} 缺少快捷键", s.id));
            }
            if s.cooldown_ticks == 0 {
                errors.push(format!("技能 {} 冷却必须 > 0", s.id));
            }
            if s.mana_cost < 0 || s.mana_cost > 10_000 {
                errors.push(format!("技能 {} 灵力消耗越界", s.id));
            }
            if !(1..=100_000).contains(&s.damage_multiplier_bp) {
                errors.push(format!("技能 {} 倍率越界", s.id));
            }
            match &s.effect {
                SkillEffect::Melee { range, arc_deg } => {
                    if *range <= 0 || *range > 10_000 {
                        errors.push(format!("技能 {} 近战范围越界", s.id));
                    }
                    if !(1..=360).contains(arc_deg) {
                        errors.push(format!("技能 {} 扇形角度越界", s.id));
                    }
                }
                SkillEffect::Projectile {
                    speed,
                    lifetime_ticks,
                    radius,
                    aoe_radius,
                } => {
                    if *speed <= 0 || *speed > 10_000 {
                        errors.push(format!("技能 {} 弹速越界", s.id));
                    }
                    if *lifetime_ticks == 0 || *lifetime_ticks > 3600 {
                        errors.push(format!("技能 {} 弹道寿命越界", s.id));
                    }
                    if *radius <= 0 || *radius > 10_000 {
                        errors.push(format!("技能 {} 弹道半径越界", s.id));
                    }
                    if *aoe_radius < 0 || *aoe_radius > 20_000 {
                        errors.push(format!("技能 {} 范围半径越界", s.id));
                    }
                }
                SkillEffect::Shield {
                    base,
                    spirit_bp,
                    duration_ticks,
                } => {
                    if *base <= 0 || *spirit_bp < 0 || *duration_ticks == 0 {
                        errors.push(format!("技能 {} 护盾参数非法", s.id));
                    }
                }
                SkillEffect::Dash { distance, ticks } => {
                    if *distance <= 0 || *ticks == 0 {
                        errors.push(format!("技能 {} 遁术参数非法", s.id));
                    }
                }
            }
            if let Some(st) = &s.status
                && (st.chance_bp > 10_000 || st.duration_ticks == 0 || st.damage_per_sec < 0)
            {
                errors.push(format!("技能 {} 状态参数越界", s.id));
            }
        }

        // ---- items ----
        for it in &self.items {
            if it.name.trim().is_empty() {
                errors.push(format!("物品 {} 缺少名称", it.id));
            }
            if it.max_stack == 0 {
                errors.push(format!("物品 {} 最大堆叠必须 > 0", it.id));
            }
            match it.kind {
                ItemKind::Equipment => {
                    if it.slot.is_none() {
                        errors.push(format!("装备 {} 必须声明 slot", it.id));
                    }
                    if it.max_stack != 1 {
                        errors.push(format!("装备 {} 最大堆叠必须为 1", it.id));
                    }
                    if it.use_effect.is_some() {
                        errors.push(format!("装备 {} 不应带使用效果", it.id));
                    }
                }
                ItemKind::Consumable => {
                    if it.use_effect.is_none() {
                        errors.push(format!("消耗品 {} 必须声明 use_effect", it.id));
                    }
                    if it.slot.is_some() {
                        errors.push(format!("消耗品 {} 不应带装备槽", it.id));
                    }
                }
                ItemKind::Material => {
                    if it.slot.is_some() || it.use_effect.is_some() {
                        errors.push(format!("材料 {} 不应带槽位或使用效果", it.id));
                    }
                }
            }
            let b = it.bonuses;
            for (label, v) in [
                ("attack", b.attack),
                ("defense", b.defense),
                ("max_hp", b.max_hp),
                ("max_mp", b.max_mp),
                ("move_speed", b.move_speed),
                ("crit_bp", b.crit_bp),
            ] {
                if !(-1000..=10_000).contains(&v) {
                    errors.push(format!("物品 {} 词条 {label} 越界", it.id));
                }
            }
            if let Some(UseEffect::Heal { hp }) = it.use_effect
                && hp <= 0
            {
                errors.push(format!("消耗品 {} 治疗量必须 > 0", it.id));
            }
            if let Some(UseEffect::RestoreMana { mp }) = it.use_effect
                && mp <= 0
            {
                errors.push(format!("消耗品 {} 回灵量必须 > 0", it.id));
            }
        }

        // ---- enemies ----
        for e in &self.enemies {
            if e.name.trim().is_empty() {
                errors.push(format!("敌人 {} 缺少名称", e.id));
            }
            if e.max_hp <= 0 || e.attack < 0 || e.defense < 0 {
                errors.push(format!("敌人 {} 数值非法", e.id));
            }
            if e.move_speed <= 0 || e.radius <= 0 || e.aggro_radius <= 0 || e.attack_range <= 0 {
                errors.push(format!("敌人 {} 移动/半径/攻击距离非法", e.id));
            }
            if e.attack_cooldown_ticks == 0 || e.windup_ticks == 0 {
                errors.push(format!("敌人 {} 冷却或前摇必须 > 0", e.id));
            }
            if !(1..=100_000).contains(&e.damage_multiplier_bp) {
                errors.push(format!("敌人 {} 倍率越界", e.id));
            }
            if e.kind == EnemyKind::Ranged
                && (e.projectile_speed.is_none()
                    || e.projectile_lifetime_ticks.is_none()
                    || e.projectile_radius.is_none()
                    || e.keep_distance.is_none())
            {
                errors.push(format!("远程敌人 {} 缺少弹道或保持距离参数", e.id));
            }
            if e.kind == EnemyKind::Ambusher && e.ambush_radius.is_none() {
                errors.push(format!("突袭敌人 {} 缺少 ambush_radius", e.id));
            }
            if e.kind == EnemyKind::Boss {
                if e.boss_phase2_hp_bp.is_none() {
                    errors.push(format!("首领 {} 缺少 boss_phase2_hp_bp", e.id));
                }
                if e.boss_slam.is_none() && e.boss_charge.is_none() {
                    errors.push(format!("首领 {} 至少需要一种特殊招式", e.id));
                }
            }
            if let Some(st) = &e.status
                && (st.chance_bp > 10_000 || st.duration_ticks == 0 || st.damage_per_sec < 0)
            {
                errors.push(format!("敌人 {} 状态参数越界", e.id));
            }
            for l in &e.loot {
                if self.item(&l.item).is_none() {
                    errors.push(format!("敌人 {} 掉落引用未知物品 {}", e.id, l.item));
                }
                if l.min == 0 || l.min > l.max || l.chance_bp > 10_000 {
                    errors.push(format!("敌人 {} 掉落区间非法 ({})", e.id, l.item));
                }
            }
            if let Some(sum) = &e.boss_summon {
                if self.enemy(&sum.enemy).is_none() {
                    errors.push(format!("首领 {} 召唤未知敌人 {}", e.id, sum.enemy));
                }
                if sum.count == 0 || sum.count > 16 || sum.hp_bp == 0 || sum.hp_bp > 10_000 {
                    errors.push(format!("首领 {} 召唤参数非法", e.id));
                }
            }
        }

        // ---- quests ----
        for q in &self.quests {
            if q.objectives.is_empty() {
                errors.push(format!("任务 {} 缺少目标", q.id));
            }
            for o in &q.objectives {
                let QuestObjective::Defeat { enemy, count, text } = o;
                if self.enemy(enemy).is_none() {
                    errors.push(format!("任务 {} 引用未知敌人 {enemy}", q.id));
                }
                if *count == 0 {
                    errors.push(format!("任务 {} 目标计数必须 > 0", q.id));
                }
                if text.trim().is_empty() {
                    errors.push(format!("任务 {} 目标缺少文本", q.id));
                }
            }
            for stack in &q.reward.items {
                if self.item(&stack.item).is_none() {
                    errors.push(format!("任务 {} 奖励引用未知物品 {}", q.id, stack.item));
                }
                if stack.quantity == 0 {
                    errors.push(format!("任务 {} 奖励数量必须 > 0", q.id));
                }
            }
        }

        // ---- maps ----
        let mut entity_ids: HashSet<u64> = HashSet::new();
        for m in &self.maps {
            self.validate_map(m, errors, &mut entity_ids);
        }

        // ---- origin starting kits ----
        for o in Origin::ALL {
            for (item, qty) in o.starting_items() {
                if self.item(item).is_none() {
                    errors.push(format!("出身 {} 的初始物品 {item} 未定义", o.id()));
                }
                if *qty == 0 {
                    errors.push(format!("出身 {} 的初始物品 {item} 数量为 0", o.id()));
                }
            }
        }

        // ---- required baseline ids (M1 contract) ----
        for required in [
            "skill.attack.basic",
            "skill.sword.qingyuan",
            "skill.fire.fireball",
            "skill.support.spirit_shield",
            "skill.movement.dun",
            "enemy.wolf",
            "enemy.vine",
            "enemy.shade",
            "enemy.boss.wolf_king",
        ] {
            let exists = self.skill(required).is_some() || self.enemy(required).is_some();
            if !exists {
                errors.push(format!("缺少 M1 必需定义 {required}"));
            }
        }
    }

    fn validate_map(&self, m: &MapDef, errors: &mut Vec<String>, entity_ids: &mut HashSet<u64>) {
        let prefix = format!("地图 {}: ", m.id);
        if m.width == 0 || m.height == 0 || m.width > 256 || m.height > 256 {
            errors.push(format!("{prefix}尺寸非法"));
            return;
        }
        if m.tiles.len() as u32 != m.height {
            errors.push(format!(
                "{prefix}行数 {} 与 height {} 不一致",
                m.tiles.len(),
                m.height
            ));
            return;
        }
        let mut legend: BTreeMap<char, TileKind> = BTreeMap::new();
        for (ch, kind_id) in &m.legend {
            let mut chars = ch.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                errors.push(format!("{prefix}图例键 `{ch}` 必须是单个字符"));
                continue;
            };
            match TileKind::from_id(kind_id) {
                Some(k) => {
                    legend.insert(c, k);
                }
                None => errors.push(format!("{prefix}未知图例地形 `{kind_id}`")),
            }
        }
        let mut grid: Vec<Vec<TileKind>> = Vec::with_capacity(m.height as usize);
        for (y, row) in m.tiles.iter().enumerate() {
            let chars: Vec<char> = row.chars().collect();
            if chars.len() as u32 != m.width {
                errors.push(format!(
                    "{prefix}第 {y} 行长度 {} 与 width {} 不一致",
                    chars.len(),
                    m.width
                ));
                return;
            }
            let mut line = Vec::with_capacity(chars.len());
            for c in chars {
                match legend.get(&c) {
                    Some(k) => line.push(*k),
                    None => {
                        errors.push(format!("{prefix}第 {y} 行出现未定义图例字符 `{c}`"));
                        line.push(TileKind::Grass);
                        continue;
                    }
                }
            }
            grid.push(line);
        }
        let in_bounds = |p: [i32; 2]| -> bool {
            p[0] >= 0 && p[1] >= 0 && p[0] < m.width as i32 && p[1] < m.height as i32
        };
        let walkable = |p: [i32; 2]| -> bool {
            in_bounds(p) && !grid[p[1] as usize][p[0] as usize].is_blocked()
        };
        if !walkable(m.spawn) {
            errors.push(format!("{prefix}出生点 {:?} 不可通行", m.spawn));
        }
        for n in &m.npcs {
            if !walkable(n.pos) {
                errors.push(format!("{prefix}NPC {} 位置 {:?} 不可通行", n.id, n.pos));
            }
        }
        for it in &m.interactables {
            if !walkable(it.pos) {
                errors.push(format!(
                    "{prefix}交互物 {} 位置 {:?} 不可通行",
                    it.id, it.pos
                ));
            }
            match it.kind.as_str() {
                "bounty_board" => {}
                "portal" => {
                    let Some(target) = &it.target_map else {
                        errors.push(format!("{prefix}传送点 {} 缺少 target_map", it.id));
                        continue;
                    };
                    let Some(tm) = self.map(target) else {
                        errors.push(format!("{prefix}传送点 {} 指向未知地图 {target}", it.id));
                        continue;
                    };
                    let Some(tp) = it.target_pos else {
                        errors.push(format!("{prefix}传送点 {} 缺少 target_pos", it.id));
                        continue;
                    };
                    if tp[0] < 0
                        || tp[1] < 0
                        || tp[0] >= tm.width as i32
                        || tp[1] >= tm.height as i32
                    {
                        errors.push(format!("{prefix}传送点 {} 目标位置越界", it.id));
                    }
                }
                other => errors.push(format!("{prefix}交互物 {} 类型未知 `{other}`", it.id)),
            }
        }
        let mut enemy_positions = Vec::new();
        for e in &m.enemies {
            if self.enemy(&e.enemy).is_none() {
                errors.push(format!("{prefix}敌人刷新引用未知敌人 {}", e.enemy));
            }
            if !walkable(e.pos) {
                errors.push(format!("{prefix}敌人 {} 位置 {:?} 不可通行", e.id, e.pos));
            }
            if e.id < 1000 {
                errors.push(format!("{prefix}敌人稳定 ID {} 必须 >= 1000", e.id));
            }
            if !entity_ids.insert(e.id) {
                errors.push(format!("敌人稳定 ID {} 重复", e.id));
            }
            enemy_positions.push(e.pos);
        }
        // Reachability from spawn across walkable tiles.
        if walkable(m.spawn) {
            let mut seen = vec![vec![false; m.width as usize]; m.height as usize];
            let mut q = VecDeque::new();
            seen[m.spawn[1] as usize][m.spawn[0] as usize] = true;
            q.push_back(m.spawn);
            while let Some([x, y]) = q.pop_front() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && nx < m.width as i32 && ny < m.height as i32 {
                        let (ux, uy) = (nx as usize, ny as usize);
                        if !seen[uy][ux] && !grid[uy][ux].is_blocked() {
                            seen[uy][ux] = true;
                            q.push_back([nx, ny]);
                        }
                    }
                }
            }
            let reachable =
                |p: [i32; 2]| -> bool { in_bounds(p) && seen[p[1] as usize][p[0] as usize] };
            for n in &m.npcs {
                if walkable(n.pos) && !reachable(n.pos) {
                    errors.push(format!("{prefix}NPC {} 不可达", n.id));
                }
            }
            for it in &m.interactables {
                if walkable(it.pos) && !reachable(it.pos) {
                    errors.push(format!("{prefix}交互物 {} 不可达", it.id));
                }
            }
            for (i, e) in m.enemies.iter().enumerate() {
                if walkable(enemy_positions[i]) && !reachable(enemy_positions[i]) {
                    errors.push(format!("{prefix}敌人 {} 不可达", e.id));
                }
            }
        }
        let _ = SlotKind::MainWeapon;
    }

    /// Convenience: convert a map definition into its grid of tile kinds (validated maps only).
    pub fn map_grid(map: &MapDef) -> Vec<Vec<TileKind>> {
        let legend: HashMap<char, TileKind> = map
            .legend
            .iter()
            .filter_map(|(k, v)| {
                let c = k.chars().next()?;
                Some((c, TileKind::from_id(v)?))
            })
            .collect();
        map.tiles
            .iter()
            .map(|row| {
                row.chars()
                    .map(|c| legend.get(&c).copied().unwrap_or(TileKind::Grass))
                    .collect()
            })
            .collect()
    }
}

fn parse_section<
    T: serde::de::DeserializeOwned,
    V,
    F: FnOnce(T) -> Vec<V>,
    S: FnOnce(&T) -> u32,
>(
    name: &str,
    sources: &BTreeMap<String, String>,
    errors: &mut Vec<String>,
    extract: F,
    schema: S,
) -> Vec<V> {
    let Some(text) = sources.get(name) else {
        errors.push(format!("缺少内容文件 {name}"));
        return Vec::new();
    };
    let value: T = match toml::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            errors.push(format!("{name}: TOML 解析失败: {e}"));
            return Vec::new();
        }
    };
    check_schema(name, schema(&value), errors);
    extract(value)
}

fn check_schema(file: &str, version: u32, errors: &mut Vec<String>) {
    if version != SCHEMA_VERSION {
        errors.push(format!(
            "{file}: 不支持的 schema_version {version}（期望 {SCHEMA_VERSION}）"
        ));
    }
}

fn index_of<T, F: Fn(&T) -> &String>(items: &[T], key: F) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        map.entry(key(item).clone()).or_insert(i);
    }
    map
}
