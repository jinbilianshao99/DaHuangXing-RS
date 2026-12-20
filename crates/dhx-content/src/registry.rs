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
    pub recipes: usize,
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
    techniques: Vec<TechniqueDef>,
    technique_idx: HashMap<String, usize>,
    recipes: Vec<RecipeDef>,
    recipe_idx: HashMap<String, usize>,
    proficiency: ProficiencyRules,
}

const FILES: [&str; 8] = [
    "skills.toml",
    "items.toml",
    "enemies.toml",
    "quests.toml",
    "maps.toml",
    "cultivation.toml",
    "techniques.toml",
    "recipes.toml",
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

        let recipes: Vec<RecipeDef> = parse_section::<RecipeFile, _, _, _>(
            "recipes.toml",
            sources,
            &mut errors,
            |f| f.recipes,
            |f| f.schema_version,
        );

        let mut cultivation_rules = CultivationRules::default();
        let mut spirit_veins: Vec<dhx_model::SpiritVein> = Vec::new();
        let mut quiet_spots: Vec<QuietSpotDef> = Vec::new();
        let mut techniques: Vec<TechniqueDef> = Vec::new();
        let mut proficiency = ProficiencyRules::default();
        if let Some(text) = sources.get("techniques.toml") {
            match toml::from_str::<TechniqueFile>(text) {
                Ok(f) => {
                    check_schema("techniques.toml", f.schema_version, &mut errors);
                    techniques = f.techniques;
                    proficiency = f.proficiency;
                }
                Err(e) => errors.push(format!("techniques.toml: TOML 解析失败: {e}")),
            }
        } else {
            errors.push("缺少内容文件 techniques.toml".to_string());
        }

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
            technique_idx: index_of(&techniques, |s| &s.id),
            techniques,
            recipe_idx: index_of(&recipes, |s| &s.id),
            recipes,
            proficiency,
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
            recipes: self.recipes.len(),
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

    pub fn techniques(&self) -> &[TechniqueDef] {
        &self.techniques
    }

    pub fn technique(&self, id: &str) -> Option<&TechniqueDef> {
        self.technique_idx.get(id).map(|i| &self.techniques[*i])
    }

    pub fn recipes(&self) -> &[RecipeDef] {
        &self.recipes
    }

    pub fn recipe(&self, id: &str) -> Option<&RecipeDef> {
        self.recipe_idx.get(id).map(|i| &self.recipes[*i])
    }

    pub fn proficiency(&self) -> &ProficiencyRules {
        &self.proficiency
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
            .chain(self.techniques.iter().map(|d| (d.id.as_str(), "tech.")))
            .chain(self.recipes.iter().map(|d| (d.id.as_str(), "recipe.")))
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
                SkillEffect::Beam { range, width } => {
                    if *range <= 0 || *range > 20_000 {
                        errors.push(format!("技能 {} 剑气射程越界", s.id));
                    }
                    if *width <= 0 || *width > 5_000 {
                        errors.push(format!("技能 {} 剑气宽度越界", s.id));
                    }
                }
                SkillEffect::Heal { base, spirit_bp } => {
                    if *base <= 0 || *base > 100_000 || !(0..=100_000).contains(spirit_bp) {
                        errors.push(format!("技能 {} 回春参数非法", s.id));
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
                ItemKind::Manual => {
                    match &it.teaches {
                        Some(tid) => {
                            if self.technique(tid).is_none() {
                                errors.push(format!("秘籍 {} 传授未知功法 {tid}", it.id));
                            }
                        }
                        None => errors.push(format!("秘籍 {} 必须声明 teaches", it.id)),
                    }
                    if it.slot.is_some() || it.use_effect.is_some() {
                        errors.push(format!("秘籍 {} 不应带槽位或使用效果", it.id));
                    }
                    if it.max_stack != 1 {
                        errors.push(format!("秘籍 {} 最大堆叠必须为 1", it.id));
                    }
                }
            }
            if it.kind != ItemKind::Manual && it.teaches.is_some() {
                errors.push(format!("非秘籍物品 {} 不应声明 teaches", it.id));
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
            if let Some(UseEffect::RestoreBoth { hp, mp }) = it.use_effect
                && (hp <= 0 || mp <= 0)
            {
                errors.push(format!("消耗品 {} 双回复量必须 > 0", it.id));
            }
        }

        // ---- technique proficiency tuning ----
        let prof = &self.proficiency;
        if prof.thresholds[0] != 0
            || prof.thresholds.windows(2).any(|w| w[0] >= w[1])
            || prof.thresholds[4] > 10_000_000
        {
            errors.push(
                "techniques.toml: proficiency.thresholds 必须以0开头、严格递增且有界".to_string(),
            );
        }
        for (i, &bp) in prof.passive_bp.iter().enumerate() {
            if !(10_000..=30_000).contains(&bp) || (i > 0 && bp < prof.passive_bp[i - 1]) {
                errors.push(format!(
                    "techniques.toml: proficiency.passive_bp[{i}] 必须≥10000、≤30000且不下降"
                ));
            }
        }
        for (i, &d) in prof.cost_discount.iter().enumerate() {
            if !(0..=10).contains(&d) || (i > 0 && d < prof.cost_discount[i - 1]) {
                errors.push(format!(
                    "techniques.toml: proficiency.cost_discount[{i}] 必须0..=10且不下降"
                ));
            }
        }
        if prof.meditation_gain == 0
            || prof.meditation_gain > 100
            || prof.cast_gain == 0
            || prof.cast_gain > 100
        {
            errors.push(
                "techniques.toml: proficiency 每刻/每次获得的熟练点必须在1..=100".to_string(),
            );
        }

        // ---- recipes (shared production executor) ----
        for r in &self.recipes {
            if r.name.trim().is_empty() {
                errors.push(format!("配方 {} 缺少名称", r.id));
            }
            if r.duration_ticks == 0 || r.duration_ticks > 216_000 {
                errors.push(format!("配方 {} 工期越界", r.id));
            }
            if r.copper > 1_000_000 {
                errors.push(format!("配方 {} 铜钱成本越界", r.id));
            }
            if r.inputs.is_empty() || r.inputs.len() > 8 {
                errors.push(format!("配方 {} 输入材料数量非法", r.id));
            }
            if r.outputs.is_empty() || r.outputs.len() > 4 {
                errors.push(format!("配方 {} 产出数量非法", r.id));
            }
            let mut seen_inputs: HashSet<&str> = HashSet::new();
            for io in &r.inputs {
                if io.qty == 0 || io.qty > 999 {
                    errors.push(format!("配方 {} 材料 {} 数量越界", r.id, io.item));
                }
                if !seen_inputs.insert(io.item.as_str()) {
                    errors.push(format!("配方 {} 重复列出材料 {}", r.id, io.item));
                }
                match self.item(&io.item) {
                    None => errors.push(format!("配方 {} 输入物品 {} 不存在", r.id, io.item)),
                    Some(def) if !matches!(def.kind, ItemKind::Material | ItemKind::Consumable) => {
                        errors.push(format!("配方 {} 输入 {} 必须是材料或消耗品", r.id, io.item));
                    }
                    Some(_) => {}
                }
            }
            let mut seen_outputs: HashSet<&str> = HashSet::new();
            for io in &r.outputs {
                if io.qty == 0 || io.qty > 999 {
                    errors.push(format!("配方 {} 产物 {} 数量越界", r.id, io.item));
                }
                if !seen_outputs.insert(io.item.as_str()) {
                    errors.push(format!("配方 {} 重复列出产物 {}", r.id, io.item));
                }
                match self.item(&io.item) {
                    None => errors.push(format!("配方 {} 产出物品 {} 不存在", r.id, io.item)),
                    Some(def)
                        if !matches!(def.kind, ItemKind::Equipment | ItemKind::Consumable) =>
                    {
                        errors.push(format!("配方 {} 产出 {} 必须是装备或消耗品", r.id, io.item));
                    }
                    Some(def) if def.kind == ItemKind::Equipment && io.qty != 1 => {
                        errors.push(format!("配方 {} 装备产物 {} 数量必须为 1", r.id, io.item));
                    }
                    Some(_) => {}
                }
            }
        }
        // Recipe graph must be acyclic: outputs may feed other recipes, never themselves.
        let n = self.recipes.len();
        let mut indegree = vec![0usize; n];
        let mut edges: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (p, producer) in self.recipes.iter().enumerate() {
            for (c, consumer) in self.recipes.iter().enumerate() {
                let linked = producer
                    .outputs
                    .iter()
                    .any(|out| consumer.inputs.iter().any(|input| input.item == out.item));
                if linked {
                    edges[p].push(c);
                    indegree[c] += 1;
                }
            }
        }
        let mut queue: VecDeque<usize> = (0..n).filter(|i| indegree[*i] == 0).collect();
        let mut visited = 0usize;
        while let Some(i) = queue.pop_front() {
            visited += 1;
            for &next in &edges[i] {
                indegree[next] -= 1;
                if indegree[next] == 0 {
                    queue.push_back(next);
                }
            }
        }
        if visited != n {
            errors.push("recipes.toml: 配方产出与投入形成循环依赖".to_string());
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

        // ---- 功法 ----
        for tech in &self.techniques {
            if tech.name.trim().is_empty() {
                errors.push(format!("功法 {} 缺少名称", tech.id));
            }
            if !(1..=100_000).contains(&tech.rate_multiplier_bp) {
                errors.push(format!("功法 {} 速度倍率越界", tech.id));
            }
            if tech.required_realm.index() > tech.max_realm.index() {
                errors.push(format!("功法 {} 的 max_realm 低于 required_realm", tech.id));
            }
            if tech.max_realm == dhx_model::Realm::Ascended {
                errors.push(format!("功法 {} 的 max_realm 非法", tech.id));
            }
            let c = &tech.combat;
            for (label, v) in [
                ("max_hp", c.max_hp),
                ("max_mp", c.max_mp),
                ("attack", c.attack),
                ("defense", c.defense),
            ] {
                if !(0..=10_000).contains(&v) {
                    errors.push(format!("功法 {} 战斗被动 {label} 越界", tech.id));
                }
            }
            for (label, v) in [
                ("element_damage_bp", c.element_damage_bp),
                ("heal_bonus_bp", c.heal_bonus_bp),
                ("shield_bonus_bp", c.shield_bonus_bp),
            ] {
                if !(0..=10_000).contains(&v) {
                    errors.push(format!("功法 {} 战斗被动 {label} 越界", tech.id));
                }
            }
            if c.element_damage_bp > 0 && tech.requires_element.is_none() {
                errors.push(format!(
                    "功法 {} 声明 element_damage_bp 时必须指定 requires_element",
                    tech.id
                ));
            }
        }

        // 冲关按整点批量结算，禁止异常配置把一次操作放大为无界工作。
        if !(1..=360).contains(&self.cultivation.breakthrough_days) {
            errors.push("cultivation.toml: breakthrough_days 必须在 1..=360 日".to_string());
        }
        if !(1..=1_000_000).contains(&self.cultivation.base_rate_per_second) {
            errors.push("cultivation.toml: base_rate_per_second 超出有效范围".to_string());
        }

        // ---- maps ----
        let mut entity_ids: HashSet<u64> = HashSet::new();
        let mut npc_ids = HashSet::new();
        let mut interactable_ids = HashSet::new();
        if let Some(id) = &self.cultivation.breakthrough_material
            && !self
                .item(id)
                .is_some_and(|it| it.kind == ItemKind::Material)
        {
            errors.push(format!("cultivation.toml: 冲关材料 {id} 未定义或不是材料"));
        }
        for m in &self.maps {
            for it in &m.interactables {
                if it.id.trim().is_empty() || !interactable_ids.insert(&it.id) {
                    errors.push(format!("maps.toml: 交互点 id 为空或重复：{}", it.id));
                }
                if it.harvest.is_some() != (it.kind == "gather") {
                    errors.push(format!(
                        "maps.toml: {} 采集点与 harvest 必须同时定义",
                        it.id
                    ));
                }
            }
            for npc in &m.npcs {
                if npc.id.trim().is_empty() || !npc_ids.insert(&npc.id) {
                    errors.push(format!(
                        "maps.toml: {} NPC id 为空或跨地图重复：{}",
                        m.id, npc.id
                    ));
                }
            }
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
            let mut topic_ids: HashSet<&str> = HashSet::new();
            for tp in &n.topics {
                if !topic_ids.insert(tp.id.as_str()) {
                    errors.push(format!("{prefix}NPC {} 话题 {} 重复", n.id, tp.id));
                }
                if let Some(gi) = &tp.give_item
                    && self.item(gi).is_none()
                {
                    errors.push(format!(
                        "{prefix}NPC {} 话题 {} 赠予未知物品 {gi}",
                        n.id, tp.id
                    ));
                }
                if let Some(ri) = &tp.require_item
                    && self.item(ri).is_none()
                {
                    errors.push(format!(
                        "{prefix}NPC {} 话题 {} 需要未知物品 {ri}",
                        n.id, tp.id
                    ));
                }
                if tp.give_qty == 0 || tp.require_qty == 0 {
                    errors.push(format!("{prefix}NPC {} 话题 {} 数量为 0", n.id, tp.id));
                }
            }
            for stop in &n.routine {
                if !walkable(stop.pos) {
                    errors.push(format!(
                        "{prefix}NPC {} 行程点 {:?} 不可通行",
                        n.id, stop.pos
                    ));
                }
                if stop.duration_secs == 0 || stop.duration_secs > 3600 {
                    errors.push(format!("{prefix}NPC {} 行程点停留时间非法", n.id));
                }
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
                "gather" => {
                    if let Some(h) = &it.harvest
                        && (!(1..=10080).contains(&h.regrow_minutes)
                            || !self.item(&h.item).is_some_and(|i| {
                                i.kind == ItemKind::Material && (1..=i.max_stack).contains(&h.qty)
                            }))
                    {
                        errors.push(format!("{prefix}采集点 {} 产物、数量或再生周期非法", it.id));
                    }
                }
                "bounty_board" | "sign" | "alchemy_furnace" | "forge" => {}
                "portal" | "door" => {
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
                for stop in &n.routine {
                    if walkable(stop.pos) && !reachable(stop.pos) {
                        errors.push(format!("{prefix}NPC {} 行程点 {:?} 不可达", n.id, stop.pos));
                    }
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
