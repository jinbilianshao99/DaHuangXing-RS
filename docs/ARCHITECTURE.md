# 架构设计（ARCHITECTURE）

## v0.8.0 增量

时钟、闭关、休整和冲关均调用 advance_world_minutes。村账按整点结算，分院按跨日次数收药和扣库，采集点按世界分钟保存到期时间，远处地图无需常驻 ECS。生计意图与地图上预置的行走日程仍分离。弟子由中立交互对象切换为敌人，复用死亡集合和地面掉落。战斗中离图再进，未死敌人按原生成规则恢复。下文为历史架构记录。

> 项目：凡人问仙录·大荒行（DaHuangXing-RS）｜当前版本 **0.7.0**｜当前迭代 **功法熟练度：五档成长、被动缩放与耗蓝减免**
> 本文描述**当前代码真实状态**（v0.5.0，2026-12-19）；设计总纲见根目录 `DaHuangXing-RS-Design-v2.0.md`，字段级桥接契约见 [BRIDGE.md](BRIDGE.md)，验证结果见 [TEST_REPORT.md](TEST_REPORT.md)。§4 保留 M2 的战斗结算基础，§4.1 为本轮新增的功法层。

## 1. 总体架构

「Rust 权威核心 + Godot 4 纯视图层」分离：

```text
Godot 4.7.2（GDScript，仅输入/渲染/UI）
  输入采样(WASD/鼠标/Q E V T X R F/G/Z/B/I/M/K/C/Esc)
  世界自绘 + HUD + 面板/道法图鉴 + 事件表现
        │ enqueue_command(JSON)          ▲ get_view / get_map / drain_events（JSON）
        ▼                                  │
dhx-godot（cdylib GDExtension，GameSession 薄桥，版本 0.5.0）
        │                                  │
        ▼                                  ▼
dhx-sim（bevy_ecs，60Hz 固定 tick）     dhx-save（三槽事务存档）
  Game: submit/step/advance/view ──SaveData──▶ SaveStore: save/load/list/inspect
        │
        ▼
dhx-content（7 个 TOML 校验 + blake3 digest）──▶ dhx-model（ID/几何/RNG/元素/命令/事件/视图/存档 DTO）
dhx-cli（bin dhx）：validate/simulate/replay/inspect-save；复用 content/sim/save，不链接 Godot
```

- **唯一权威**：位置、移动/碰撞、技能结算、伤害、状态、灵印与五行连携、死亡/掉落、任务、因果、时钟、修炼与 NPC 日程都在 `dhx-sim`；Godot 不重复计算规则。
- **确定性**：固定 60Hz、整数定点坐标/倍率、`DetRng` 按 seed+领域+tick+实体派生；同版本、seed、内容 digest、命令序列得到相同 `state_hash`。
- **数据驱动**：技能/物品/敌人/悬赏/地图/修炼规则/功法均在 `data/*.toml`，`ContentRegistry` 加载期汇总全部错误并拒绝未知字段。

## 2. Crate 边界与依赖

| Crate | 类型 | 职责 |
|---|---|---|
| `dhx-model` | lib | `EntityId` 等强类型 ID、`Pos/Vec2` 定点几何、`Element` 相生相克、`Realm/Stage`、角色档案、`Command/EventKind`、`SaveData`、`ViewSnapshot`/`EntityMarkView`、`DetRng`。无 ECS/Godot/IO。 |
| `dhx-content` | lib | 解析并校验 `skills/items/enemies/quests/maps/cultivation/techniques.toml`；严格 schema、跨引用、地图 BFS 可达；不可变 `ContentRegistry` + digest。技能组件 Melee/Projectile/Shield/Dash/**Beam/Heal**，状态 Poison/Burn/**Chill**。 |
| `dhx-sim` | lib | `Game` 门面、ECS 组件/资源、13 个固定串行系统、`rules.rs` 纯规则（伤害、派生属性、灵印反应、基点缩放）、`util.rs` 几何（圆-格碰撞、滑动、扇形、**直线剑气**）、`spawn.rs`、`view.rs`、`cultivation.rs`、`bot.rs` 无头验收。不依赖 save/Godot。 |
| `dhx-save` | lib | `SaveStore::{save,load,list,inspect}`、manifest/generations 两代轮换、blake3 校验、回退、原子写入；仅依赖 model DTO。 |
| `dhx-godot` | cdylib | `GameSession`（RefCounted），所有方法收发 JSON；版本常量 `BRIDGE_VERSION="0.5.0"`。 |
| `dhx-cli` | bin `dhx` | `validate/simulate/replay/inspect-save`，退出码 0/1/2。 |

依赖方向：`dhx-model ← dhx-content ← dhx-sim ← {dhx-godot, dhx-cli}`；`dhx-save` 仅依赖 `dhx-model`，由 godot/cli 组装。业务 `unsafe` 仅 gdext 必需的 `#[gdextension] unsafe impl ExtensionLibrary` 入口。

## 3. 固定 tick 调度（`Game::build_schedule`）

`Game::step()` 运行一次 Schedule；`advance(ticks)` 循环；`advance_realtime(delta)` 单次 clamp 到 0.25s、最多 15 tick，余量保存在 `TimeAccum`。顺序固定为 `.chain()`：

| # | 系统 | 职责 |
|---:|---|---|
| 1 | `sys_apply_commands` | 清空有界命令队列（256），处理 move/aim/cast/defend/interact/pickup/equip/unequip/use_item/accept_quest/claim_quest/meditate/breakthrough/advance_world/talk/learn_technique/set_technique。非法输入发 `error` 事件不中断。`start_cast` 校验存活/格挡/收招/冷却/灵力；**回春满血且无异常在扣费前拒绝**；通过后扣灵力、写冷却、进入前摇。 |
| 2 | `sys_player_move` | 遁术逐 tick 位移；否则按住方向移动、格挡减速、圆-格碰撞滑动。 |
| 3 | `sys_player_cast` | 清过期护盾；前摇结束调用 `resolve_cast` 一次：Melee 扇形、Projectile 生成弹道、Shield（土元素亲和加成）、Dash、**Beam**（`beam_endpoint` 遇墙截断，`in_beam` 命中路径内全部可见敌人，按领域 id 稳定排序后逐个 `damage_enemy`）、**Heal**（`(base+神识×spirit_bp/10000)×灵根亲和`，封顶，驱散全部玩家异常）。后摇结束清施法。 |
| 4 | `sys_enemy_ai` | 潜行显形、索敌、近战/远程/首领震地/冲锋/召唤；**寒滞状态使主动移动速度按 `CHILL_SPEED_BP=6500` 缩放**；前摇/冲锋阶段可被非首领破招打断转入 Recover。 |
| 5 | `sys_projectiles` | 玩家/敌方弹道推进、碰墙、命中、爆炸 AoE、伤害与状态施加；稳定 id 顺序。 |
| 6 | `sys_statuses` | 敌人/玩家 Poison/Burn 每 60 tick 结算 `damage_per_sec`；Chill 仅计时无伤害；到期移除，同类型替换不叠加。 |
| 7 | `sys_deaths` | 敌人死亡：登记、功德/业障账本、铜钱、独立随机流掉落、任务进度；玩家死亡：扣 10% 铜钱、回石灯渡半血半灵复活。 |
| 8 | `sys_pickup` | 650 子单位内自动拾取，堆叠/30 格上限，满包不销毁。 |
| 9 | `sys_meditate` | 打坐每 60 tick 回气血上限/50、灵力上限/20（至少1），发 heal。 |
| 10 | `sys_cultivate` | 打坐修为按 Q=B×灵根×悟性×环境×功法累积、小境界自动精进；处理冲关与闭关等（`cultivation.rs`）。 |
| 11 | `sys_npc_ai` | NPC 沿路线点行走/停留/活动文本；同步 `NpcStatesCache` 供离图/存档。 |
| 12 | `sys_clock` | tick+1；每 60 tick world_minute+1；12×30 日历。 |
| 13 | `sys_revision` | Revision+1，驱动视图刷新。 |

新增系统必须插入该链并说明读写集合与顺序依赖；不得依赖 ECS 并行遍历顺序。

## 4. M2 战斗结算数据流

1. **元素来源**：技能 `def.element` 优先，否则主武器元素；灵根亲和 `affinity_bp` 对元素技能生效（无元素技能 10000）。
2. **伤害**：`compute_damage(attack, multiplier_bp, element×affinity, crit, defense, defending)` 全程 i128 中间值、最后一步四舍五入；基础克制倍率 1.25/0.8/1.0。
3. **`damage_enemy` 统一后处理**（所有玩家 Melee/Beam/Projectile/爆炸都经过它）：
   - 读取目标 `Enemy.mark`（仅未过期）；若来袭元素存在，调用 `reaction_between(old,incoming)`：旧生新→`Resonance`，新克旧→`Overcome`，同元素或其他→None。
   - 计算基础伤害后按反应倍率 `scale_bp`：共鸣 12000（+20%）、破招 11500（+15%）；`bonus_damage` 为增量。
   - 扣血并发出 `Damage`；若有反应：共鸣回复玩家 5 灵力（封顶）并记 `mana_restored`；破招在非首领且目标存活且处于 Windup/Charging 时清除 `pending`、转 Recover 48 tick、记 `interrupted=true`；消耗旧印；发 `ElementReaction`。
   - 无反应且目标存活：写入/刷新 `ElementMark{element,expires_tick=tick+300}`。无元素攻击不改灵印。
   - 最后按技能 `status` 施加状态（Chill 100% 概率、持续180 tick、不造成伤害）。
4. **表现分离**：`BeamFired` 仅表现轨迹（from/to/width/element）；Godot `game.gd` 将事件转成 `world_view.add_beam/add_reaction/add_floater/toast` 并写 `cast_log/beam_log/reaction_log` 诊断；HUD/道法图鉴只读 ViewSnapshot/技能定义。
5. **不变量**：灵印/寒滞/冷却/前摇均不写存档；`SaveData` 无变化（schema 3）；`state_hash` 只哈希 SaveData，故瞬时表现不影响确定性哈希语义。

### 关键常量

| 常量 | 值 | 位置 |
|---|---:|---|
| `PLAYER_RADIUS` | 300 子单位 | `systems.rs` |
| `PICKUP_RADIUS` / `INTERACT_RADIUS` | 650 / 1300 | `systems.rs` |
| `MAX_INVENTORY_SLOTS` / `COMMAND_QUEUE_LIMIT` / `EVENT_BUFFER_LIMIT` | 30 / 256 / 4096 | `systems.rs` / `components.rs` |
| `MARK_DURATION_TICKS` | 300（5s） | `rules.rs` |
| `RESONANCE_BONUS_BP` / `RESONANCE_MANA_GAIN` | 12000（×1.20） / 5 | `rules.rs` |
| `OVERCOME_BONUS_BP` / `OVERCOME_STAGGER_TICKS` | 11500（×1.15） / 48（0.8s） | `rules.rs` |
| `CHILL_SPEED_BP` | 6500（×0.65） | `rules.rs` |
| `TILE_UNITS` / `RNG_ALGORITHM_VERSION` | 1000 子单位/格 / 1 | `geometry.rs` / `rng.rs` |

## 4.1 v0.5.0 功法被动数据流

1. **定义**：`TechniqueDef.combat: TechniqueCombat`（`dhx-content/src/types.rs`）由 `data/techniques.toml` 的 `[techniques.combat]` 反序列化，字段为 `max_hp/max_mp/attack/defense/element_damage_bp/heal_bonus_bp/shield_bonus_bp`。缺省全零；registry 校验属性在 `0..=10000`、百分比加成基点非负且 `element_damage_bp>0` 必须声明 `requires_element`。
2. **生效资格**：`rules::active_technique_def(reg, active, learned)` 仅返回同时已研习且在注册表中的主修功法。`recompute_player_stats` 用 `derived_stats_with_technique(attrs, bonuses, combat)` 重算派生 `max_hp/max_mp/attack/defense`，随后把当前 hp/mp 截到新上限；**不恢复、不补满**。新游戏尚未研习功法时 `combat=None`，与此前完全一致。
3. **触发时机**：`learn_technique`（首门功法自动主修）、`set_technique`（换修）、`equip/unequip` 与 `Game::from_save` 都走同一派生函数；视图 `TechniqueView.combat_summary` 与提示只展示摘要，不参与计算。
4. **直接元素伤害**：`damage_enemy` 在 `compute_damage` 后检查主修功法的 `requires_element == incoming element`，按 `10000 + element_damage_bp` 用 `scale_bp` 放大基础伤害；随后才按旧灵印计算相生/相克倍率。`bonus_damage = boosted - tech_dmg`，只表示连携增量；反应类型/回灵/打断逻辑不变。无元素或元素不匹配不加成。
5. **治疗与护盾**：`resolve_cast` 的 Heal 在 `base + 神识×spirit_bp` 后按 `heal_bonus_bp` 放大，再乘木灵根亲和并封顶；Shield 在基础值后按 `shield_bonus_bp` 放大，再乘土灵根亲和并封顶。加成只来自主修，不叠加其他功法。
6. **持久化**：`save_schema` 仍为 3，存档只保存已学/主修 id 与当前 hp/mp；读档重算上限并截断，不改变内容 digest 兼容策略。所有算术走既有 `scale_bp` 整数基点舍入，无浮点、无新增随机流。

## 4.2 v0.6.0 共享生产执行器

- `dhx-content`：`RecipeDef/StationKind`、第8个内容文件 `recipes.toml`；校验输入输出类别/范围/重复与Kahn循环检测；`ContentRegistry::{recipes,recipe}`、`LoadReport.recipes`；桥接 setup report 增 recipes。
- `dhx-model`：`Command::{StartCraft,CancelCraft,ClaimCraft}`、`CraftJobSave` 在 `PlayerSave.craft_job`（serde default）、`ProductionView/RecipeView/CraftJobView`、`EventKind::Craft*`、`UseEffect::RestoreBoth`。
- `dhx-sim/systems.rs`：`start_craft`（单任务/工位距离≤1300/材料/铜钱校验→扣料扣钱→写任务）、`cancel_craft`（仅未完工→试算返还全部材料铜钱→清任务）、`claim_craft`（仅ready且工位匹配→试加产物入包→清任务）、`sys_production`（`sys_clock`之后，tick≥ready_tick；试加产物全部成功才入包，否则ready=true保留）；`use_item` RestoreBoth分别封顶、至少一项有缺口才消耗。
- 固定调度现为14系统：`sys_apply_commands→player_move→player_cast→enemy_ai→projectiles→statuses→deaths→pickup→meditate→cultivate→npc_ai→clock→production→revision`。
- 存档仍schema3：任务仅保存 recipe_id/started_tick/ready_tick/ready，材料与铜钱已从背包/铜钱扣除故不重复保存；产物完工时才生成，不在任务中预存。`from_save`拒绝未知配方或工期不一致的损坏任务为None（保守丢弃无效任务字段，不产生材料凭空复制）。
- Godot：`panels.gd::open_production` 工坊面板；`game.gd` 处理工位 `interacted` 开面板、三信号提交命令、`production_log`；`world_view.gd` 绘制丹炉/锻炉。

## 4.3 v0.7.0 功法熟练度数据流

- `ProficiencyRules` 在 `techniques.toml [proficiency]`，`ContentRegistry::proficiency()` 提供经校验的不可变规则；`TechniqueFile.proficiency` 缺省 Default。
- `rules.rs` 纯函数：`mastery_rank/progress/scaled_combat/active_scaled_combat/technique_matches_element/mastery_cost_discount_for/effective_mana_cost`。被动缩放沿用 `scale_bp`；未改技能冷却、前摇、持续伤害或反应倍率。
- `systems.rs::grant_technique_proficiency` 校验当前有效主修后增加点数并封顶；跨档时 `recompute_player_stats` + `TechniqueMasteryUp` + toast。`sys_meditate` 在满60 tick回血回蓝后给主修+meditation_gain（满血蓝也增长）；`resolve_cast` 在主动神通完成匹配检查后给+cast_gain（被拒绝施法不进入）。
- `start_cast` 与 `view.rs::SkillView.mana_cost` 共用 `mastery_cost_discount_for/effective_mana_cost`；`resolve_cast` 的护盾/治疗、`damage_enemy` 的直接元素增伤、`recompute_player_stats`、`from_save` 共用 `active_scaled_combat`。
- `PlayerData/PlayerSave.technique_proficiency:BTreeMap<String,u64>` 仅存已学有效ID，from_save过滤并封顶；视图输出档位/进度/倍率/减免与缩放摘要。`game.gd` 记录 `mastery_log`，`panels.gd` 行囊已学卡片显示 `TechniqueMastery_<id>`；为容纳新行将行囊左右滚动最小高收至210/170，压力实测h666、已学一行h682。

## 5. 状态、存档与持久化边界

- `SaveData`（schema 3）：玩家档案/属性/境界/修为/寿元、位置/气血/灵力/护盾、背包/装备、铜钱/功德/业障、灵石、已学功法/主修功法、话题标记、任务状态/进度、已死亡敌人稳定 id、地面掉落、实体/事件 id 分配器、功德账本、NPC 离图状态缓存。
- **不保存**：ECS 临时 Entity 句柄、渲染节点/相机/飘字、冷却、施法进度、灵印、寒滞/中毒/灼烧状态、护盾到期 tick（读档后从零/空开始，既有边界）。
- 三槽 `slots/slot_<1..3>/manifest.json + generations/<gen>/world.json`；保留两代；最新损坏回退；`Game::from_save` 校验 schema 与 `content_digest`，不一致明确拒绝（无迁移）。
- 静态 NPC/交互物使用保留 id 段，不消耗持久化 `IdAlloc`，避免读档哈希漂移。

## 6. Godot 视图层（`godot/scripts`）

| 脚本 | 职责 |
|---|---|
| `main.gd` | 启动、便携/导出数据目录、注册 InputMap、主菜单↔游戏屏切换、主菜单存读档。 |
| `theme.gd` | 宣纸/墨/玉/铜色板、StyleBox、按钮/面板/进度条变体、锚点辅助、元素颜色/汉字、物品/任务格式化。 |
| `backdrop.gd` / `creation.gd` | 水墨背景；建角卷轴、出身/灵根/属性分配与校验。 |
| `world_view.gd` | 自绘全部图块、敌人（CC0 像素序列帧 + 程序化回退）、NPC、交互物、玩家、弹道、掉落、预警；M2 新增敌人**灵印徽记**、`add_beam` 剑虹、`add_reaction` 扩散灵环/题字、可着色爆炸；v0.5.0 在 `_draw_enemy_shape` 增赤焰妖狐与玄铁残傀的原创程序化造型（不依赖新贴图）。 |
| `skill_slot.gd` | 紧凑技能槽 100×74：快捷键、五行汉字徽记、名称、就绪/灵力不足/冷却秒数、冷却遮罩。 |
| `hud.gd` | 状态/修为/护盾/异常、日历地图、悬赏追踪、首领血条、**4×2 八格技能栏**、交互提示、toast、受击红晕、身死遮罩；提示含 B 道法。 |
| `panels.gd` | 行囊装备（**左右两列固定高度视窗内滚动**，24 条压力布局高 686px）、功法研习/主修、悬赏、修炼、NPC 对话、存读档、暂停、结算、**道法图鉴(B)**；v0.5.0 功法卡片增 `TechniquePassive_<id>` 被动摘要标签，道法图鉴补异兽弱点提示。面板动作走信号，不直接写游戏状态。 |
| `game.gd` | 帧驱动 `session.step(delta)`→`get_view`→`drain_events`；键鼠采集→命令；面板联动；事件→飘字/爆炸/剑虹/灵环/提示；M2 键 T/V/X/B；诊断日志 `error_log/cast_log/beam_log/reaction_log`。 |

坐标：世界 1000 子单位/格，渲染 32px/格；相机跟随并 clamp；面板打开时屏蔽角色输入但世界继续，暂停冻结模拟。

## 7. 测试与质量门禁

- Rust（v0.7.0）：`dhx-model` 22、`dhx-content` 4、`dhx-save` 6、`dhx-sim` 库 12、`acceptance` 1、`combat_m2` 7、`combat_builds` 7、`cultivation` 9、`gameplay` 7、`mastery` 5、`production` 8、`world_m4` 6、`dhx-cli` 9 = **103 项**（当次门禁计数见 TEST_REPORT）。
- Godot：`smoke.gd` 桥接（0 失败）；`ui_smoke.gd` 真实场景/面板/八格/24 条行囊压力/道法图鉴（0 失败）；`e2e_play.gd` 窗口真实输入完整流程与截图（结果见 TEST_REPORT）。
- `scripts/check.ps1`：fmt→check→clippy -D warnings→test→release build→同步数据→release 扩展→Godot import+smoke。任何一步非零退出即失败。

## 8. 当前边界

- 只有手工地图（石灯渡/黑风林/5 室内），无 Chunk/开放世界；NPC 无绕障寻路与自主经济；无宗门/市场/生产/天劫/音频/设置。
- 战斗组件 6 种，尚无 Summon/Teleport/Channel/持续引导；共 6 类敌人（2 只 v0.5.0 精英）但无新首领；功法仅单主修固定被动，无熟练度/技能树；数值为初值。
- 旧版 Godot 项目迁移与 Web/Wasm 未做；Linux 仅见发布脚本的当次实测记录；无性能基准/压测。
