# 架构设计（ARCHITECTURE）

> 项目：凡人问仙录·大荒行（DaHuangXing-RS）｜版本 0.1.0｜里程碑 M1（首个可玩垂直切片，已实现并通过本机验收，见 `docs/TEST_REPORT.md`）
> 本文描述**当前代码真实状态**；设计总纲见根目录 `DaHuangXing-RS-Design-v2.0.md`（下称“设计稿”），桥接字段级契约见 `docs/BRIDGE.md`。

## 1. 总体架构

项目采用「Rust 权威核心 + Godot 4 纯视图层」的分离架构：

```
Godot 4.7.2（GDScript）
  输入采样（WASD/鼠标/技能键）  渲染（地图/实体/弹道/掉落/预警）  UI 面板与提示
        │ enqueue_command(JSON)             ▲ get_view / get_map / drain_events（JSON）
        ▼                                    │
dhx-godot（cdylib，GDExtension 桥）
  GameSession：setup / new_game / load_game / enqueue_command / step / ...
        │                                    │
        ▼                                    ▼
dhx-sim（bevy_ecs，60Hz 固定 tick）     dhx-save（三槽事务存档）
  Game：submit/step/view/snapshot  ──SaveData──▶  SaveStore：save/load/list/inspect
        │
        ▼
dhx-content（5 个 TOML 校验 + digest） ──▶ dhx-model（ID、几何、RNG、五行、角色、命令/事件/视图/存档 DTO）

dhx-cli（bin `dhx`）：validate / simulate / replay / inspect-save —— 复用 dhx-content、
dhx-sim（含 bot 验收脚本）、dhx-save，不链接 Godot。
```

- **唯一权威**：位置、战斗形状与命中、伤害、死亡、掉落、任务、功德/业障、时钟均在 `dhx-sim`；Godot 不计算第二次伤害。
- **确定性**：核心模拟不读系统时钟、不读真实文件路径、不使用线程随机；相同 seed + 相同内容 digest + 相同命令序列得到相同状态哈希（见 §6）。
- **M1 范围**：两张有限地图、静态 NPC、一个悬赏、5 个技能（普攻 + 4 神通）、4 种敌人、18 个物品、三槽存档；修炼/宗门/经济/NPC 生态不在 M1（ADR-013）。

## 2. Crate 边界与依赖方向

工作区成员（`Cargo.toml`，resolver = 3，edition 2024，rust-version 1.100）：

| Crate | 类型 | 直接依赖（实际 Cargo.toml） | 职责 |
|---|---|---|---|
| `dhx-model` | lib | serde、blake3（dev：serde_json） | 强类型 ID（`EntityId`/`ItemInstanceId`/`CommandId`/`EventId`）、`Pos`/`Vec2` 定点几何、`DetRng`、`Element`、`Realm`、角色创建（`CharacterProfile`/`Origin`/`SpiritualRoot`/`Attributes`）、`Command`/`CommandEnvelope`、`DomainEvent`/`EventKind`、存档 DTO（`SaveData` 等）、视图 DTO（`ViewSnapshot`/`MapView`/`CreationOptions`）。**不含 ECS、引擎、时钟、文件系统**。 |
| `dhx-content` | lib | dhx-model、serde、toml、thiserror、blake3 | 读取并严格校验 5 个内容文件（`skills.toml`/`items.toml`/`enemies.toml`/`quests.toml`/`maps.toml`），构建不可变 `ContentRegistry` 与 blake3 digest；跨引用与地图可达性 BFS 校验。 |
| `dhx-sim` | lib | dhx-model、dhx-content、bevy_ecs 0.20.1、serde、serde_json、thiserror、blake3 | 权威模拟：`Game` 门面（`new`/`from_save`/`submit`/`step`/`advance`/`advance_realtime`/`drain_events`/`view`/`map_view`/`snapshot`/`state_hash`）、ECS 组件与资源、11 个固定顺序系统、纯规则函数（`rules.rs`）、刷怪与切图（`spawn.rs`）、碰撞与几何工具（`util.rs`）、视图构建（`view.rs`）、无头验收脚本玩家（`bot.rs`）。**不依赖 dhx-save、不依赖 Godot、不访问真实路径或墙钟**。 |
| `dhx-save` | lib | dhx-model、serde、serde_json、thiserror、blake3 | 三槽存档：`SaveStore::{save, load, list, inspect}`、manifest/generations 轮换、blake3 校验、回退上一代、原子写入。**只依赖 dhx-model 的 DTO**。 |
| `dhx-godot` | cdylib | dhx-model、dhx-content、dhx-sim、dhx-save、serde、serde_json、godot 0.5.6（feature `api-4-7`） | GDExtension 桥：注册 `GameSession`（`RefCounted`），所有方法收发 JSON 字符串，内部转调 `Game`/`SaveStore`。 |
| `dhx-cli` | bin `dhx` | dhx-model、dhx-content、dhx-sim、dhx-save、serde、serde_json、clap 4.6.10、thiserror | 命令行工具：`validate` / `simulate` / `replay` / `inspect-save`（M1 实现 4 个命令）。 |

依赖方向（箭头 = “依赖”）：

```
dhx-model ◄── dhx-content ◄── dhx-sim ◄── dhx-godot
    ▲                            ▲       ◄── dhx-cli
    └──────────── dhx-save ─────┘（dhx-save 只依赖 dhx-model；由 dhx-godot / dhx-cli 组装）
```

说明：

- 与设计稿 §11.2 的意图一致：`sim` 不依赖 `save`；`SaveData` 定义在 `dhx-model`，由 `dhx-sim::Game::snapshot()` 产出、由 `dhx-save` 落盘、由 `dhx-sim::Game::from_save()` 重建。
- 代码中 `dhx-save` 的直接依赖只有 `dhx-model`（不依赖 `dhx-sim`），依赖注入发生在 `dhx-godot` 与 `dhx-cli`。
- 业务代码中唯一的 `unsafe` 是 `crates/dhx-godot/src/lib.rs` 的 `#[gdextension] unsafe impl ExtensionLibrary for DhxExtension {}`（gdext 绑定要求）；其余 crate 无 `unsafe`。
- 设计稿 §11.2 目录中的 `clock/map/actor/...` 子模块在 M1 尚未拆分：当前为 `components.rs` / `systems.rs` / `rules.rs` / `spawn.rs` / `view.rs` / `util.rs` / `bot.rs` / `error.rs` / `game.rs` 的扁平结构。

## 3. 固定 tick 调度

- 逻辑频率 60 Hz（每 tick = 1/60 s）。`Game::step()` 运行一次 `Schedule`；`Game::advance(ticks)` 循环调用。
- `Game::advance_realtime(delta_seconds)`（桥接 `step(delta)` 与 Godot 帧循环使用）：
  - 非有限值或 `<= 0` 的 delta 直接返回 0；
  - `delta` 上限 **0.25 s**（防螺旋）；`TimeAccum.accum += clamped * 60.0`，执行 `floor(accum)` 个 tick（**单次最多 15 tick**），余量保留在 `accum`；
  - 返回本次实际执行的 tick 数。
- 调度为 bevy_ecs `Schedule` 上一条 `.chain()` 串行的 **11 个独占系统**（`crates/dhx-sim/src/game.rs::build_schedule`），全部以 `&mut World` 操作，不依赖 ECS 遍历顺序决定权威结果（需要稳定顺序处按领域 ID 排序）。

| 顺序 | 系统（`systems.rs`） | 主要职责 |
|---:|---|---|
| 1 | `sys_apply_commands` | 取出并清空 `PendingCommands`（入队上限 256，满则 `submit` 返回 `queue_full`）。逐条处理 `Command`：`move`/`aim`/`cast`/`defend`/`interact`/`pickup`/`equip`/`unequip`/`use_item`/`accept_quest`/`claim_quest`/`meditate`。校验失败不中断游戏，发出 `error` 事件（如 `on_cooldown`、`insufficient_mana`、`busy`、`not_near_board`、`inventory_full`）。施法在命令阶段即扣灵力、写冷却并进入前摇；`equip`/`use_item`/`pickup`/`interact`/接榜/领奖也在此阶段结算。 |
| 2 | `sys_player_move` | 死亡时跳过。若处于遁术 `DashState`，按每 tick 位移 `move_circle`（含碰撞与沿墙滑动）并递减剩余 tick。否则读取 `InputState`：格挡时移速 ×60%；移动会取消打坐；朝向在非施法收招时更新为移动方向。 |
| 3 | `sys_player_cast` | 检查护盾过期（`tick >= shield_expires_tick` 清零）。前摇到达 `windup_end` 时结算一次（`resolved` 标记）：`Melee` 扇形范围内敌人（距离 ≤ range + 目标半径，且在 ±arc/2 内，命中列表按领域 ID 排序）；`Projectile` 生成弹道实体（若出生点碰地形则退回玩家位置）；`Shield` 取 `max(当前护盾, base + 灵识×spirit_bp/10000)` 并刷新持续时间；`Dash` 写入 `DashState`（distance/ticks 整除）。到达 `recovery_end` 清除施法状态。 |
| 4 | `sys_enemy_ai` | 敌人状态机 `Idle/Chase/Windup/Charging/Recover`：潜行敌人（影魅）接近后显形；首领半血进入二阶段（`boss_phase2_hp_bp`）、一次性召唤（`boss_summon`）、震地（`boss_slam`，带 `telegraph` 事件）与冲锋（`boss_charge`，带 `telegraph` 事件）；远程敌人（毒藤妖）发射弹道；近战敌人前摇后按 `hit_at` 结算。 |
| 5 | `sys_projectiles` | 弹道过期销毁；每 tick 位移 `dir` 并做 `circle_collides` 检测（玩家 AoE 弹道撞墙即在落点爆炸）；玩家弹道命中敌人（`aoe_radius>0` 时接触即爆炸；否则命中最近的一个未命中目标）并结算伤害；敌方弹道命中玩家结算伤害。爆炸按 `aoe_radius + 目标半径` 命中范围内所有敌人，并发出 `telegraph{shape:"explosion"}` 事件。 |
| 6 | `sys_statuses` | 敌人与玩家的持续伤害状态（中毒/灼烧）：每 60 tick 扣一次 `damage_per_sec`，到期移除；状态不叠加，同类型替换。 |
| 7 | `sys_deaths` | 敌人 `hp <= 0`：写入 `DeadEnemies`、发 `death`；按 `karma_reward`/`sin_reward` 增加功德/业障并记 `KarmaLog` 账本；按 `copper` 给铜钱；按 `loot` 逐项用独立随机流（seed, "loot", 敌人稳定 ID, 条目序号）判定掉落并生成地面掉落（记录在 `DropRegistry` + 掉落实体）；销毁敌人；推进任务进度（仅 `Active` 任务，`Defeat` 目标计数封顶；全部完成 → `Completed` + 事件/提示）。玩家 `hp <= 0`：损失 10% 铜钱（整除）、清空施法/遁术/状态/格挡/打坐，回到石灯渡出生点，气血=上限/2、灵力=上限/2、护盾清零，发 `player_died`/`player_respawned`/toast。 |
| 8 | `sys_pickup` | 玩家存活时，对 650 子单位（`PICKUP_RADIUS`）内的地面掉落按掉落 ID 升序自动拾取：可堆叠物品先合并已有堆叠，再占用背包格（上限 30 格 `MAX_INVENTORY_SLOTS`）；拾取数量可部分成功，剩余数量保留在地面；完全无法拾取时不销毁物品，并每 120 tick 最多提示一次“背包已满”。 |
| 9 | `sys_meditate` | 打坐中且 `tick % 60 == 0`：每 60 tick 回复气血 `max_hp/50`（至少 1）与灵力 `max_mp/20`（至少 1），不超过上限；回复气血时发 `heal` 事件。打坐由 `Meditate{on}` 开关，移动/施法/格挡会取消。 |
| 10 | `sys_clock` | `tick += 1`、`sub_ticks += 1`；每 60 tick `world_minute += 1`（即 1 现实秒 = 1 游戏分钟；60 现实秒 = 1 游戏小时）。日历：12 月 × 30 天 × 24 小时 × 60 分钟（`Calendar::from_world_minute`）；新游戏起始 `world_minute = 480`（大荒历 1 年 1 月 1 日 08:00）。 |
| 11 | `sys_revision` | `Revision += 1`（视图 `revision` 字段来源）。 |

与设计稿 §11.4 的 9 个概念阶段相比，M1 是 11 个串行系统的简化实现：没有独立的 NPC 意图、世界时间到期系统、经济/关系/宗门系统；`Npc` 仅静态对话与悬赏板/传送点交互。新增系统必须插入这条显式链并说明顺序依赖，不得依赖 ECS 并行遍历顺序。

### 3.1 关键常量（`dhx-sim`）

| 常量 | 值 | 位置 |
|---|---:|---|
| `PLAYER_RADIUS` | 300 子单位 | `systems.rs` |
| `PICKUP_RADIUS` | 650 子单位 | `systems.rs` |
| `INTERACT_RADIUS` | 1300 子单位 | `systems.rs` |
| `MAX_INVENTORY_SLOTS` | 30 | `systems.rs` |
| `COMMAND_QUEUE_LIMIT` | 256 | `components.rs` |
| `EVENT_BUFFER_LIMIT` | 4096（超出时丢弃最旧事件并累加 `overflow_dropped`） | `components.rs` |
| `TILE_UNITS` | 1000 子单位/格 | `dhx-model/src/geometry.rs` |
| `RNG_ALGORITHM_VERSION` | 1 | `dhx-model/src/rng.rs` |

## 4. ECS 组件与资源一览

`Game` 拥有 `bevy_ecs::World`（独立使用 bevy_ecs，不引入完整 Bevy）。ECS `Entity` 是临时句柄、**不持久化**；持久对象携带 `DomainEntity(u64)` 稳定领域 ID（玩家固定为 `EntityId::PLAYER = 1`）。

### 4.1 组件（`crates/dhx-sim/src/components.rs`）

| 组件 | 字段/说明 | 挂载对象 |
|---|---|---|
| `DomainEntity(u64)` | 稳定领域 ID | 玩家、敌人、NPC、交互物、弹道、掉落 |
| `Position(Pos)` | 逻辑坐标（子单位） | 玩家、敌人、NPC、交互物、弹道、掉落 |
| `Facing(Vec2)` | 朝向（长度 1000 的向量） | 玩家、敌人、弹道 |
| `Vitals` | `hp, max_hp, mp, max_mp, shield, shield_expires_tick` | 玩家、敌人 |
| `CombatStats` | `attack, defense, crit_bp, move_speed` | 玩家、敌人 |
| `PlayerTag` | 标记玩家实体 | 玩家 |
| `Enemy` | `def_id, kind, state(AiState), aggro, hidden, next_attack_tick, recovery_end_tick, pending(Option<PendingAttack>), charge_dir, charge_until_tick, charge_hit, charge_mult_bp, next_slam_tick, next_charge_tick, phase, summoned, statuses` | 敌人 |
| `Npc` | `def_id, name, dialogue, sprite` | 石灯渡静态 NPC |
| `Interactable` | `id, kind(bounty_board / portal), label, text, target_map, target_pos` | 悬赏板、传送点 |
| `Projectile` | `owner, owner_is_player, skill_id, element, multiplier_bp, affinity_bp, dir, radius, aoe_radius, expires_tick, remaining_hits, status, hit, attack` | 弹道 |
| `DropTag` | 标记地面掉落（权威记录在 `DropRegistry`） | 掉落 |

辅助数据类型：`AiState`、`PendingAttack`（`Melee`/`Ranged`/`Slam`/`Charge`）、`StatusInstance`（`kind, damage_per_sec, expires_tick, next_tick, source_is_player`）。

### 4.2 资源（`components.rs`）

| 资源 | 内容/用途 |
|---|---|
| `RegistryRes(Arc<ContentRegistry>)` | 不可变内容注册表与 digest |
| `ClockRes { tick, world_minute, sub_ticks }` | 逻辑 tick 与世界分钟 |
| `WorldSeedRes(u64)` | 世界种子（RNG 流派生输入） |
| `IdAlloc { next_entity }` | 稳定实体 ID 分配器（新游戏从 100_000 起） |
| `EventBus { events: VecDeque<DomainEvent>, next_id, overflow_dropped }` | 有界领域事件队列（上限 4096） |
| `InputState { move_dx, move_dy }` | “按住”语义的移动输入 |
| `PendingCommands { queue: VecDeque<CommandEnvelope>, next_id }` | 待执行命令队列（上限 256） |
| `PlayerEntity(Entity)` | 玩家 ECS 句柄 |
| `PlayerData` | 姓名、出身、年龄、灵根、最终属性、境界、铜钱、功德/业障、背包 `Vec<ItemInstance>`、装备 `Equipment`、`next_item_id`、格挡/打坐标志、施法 `CastState`、冷却表 `BTreeMap<skill_id, ready_tick>`、遁术 `DashState`、状态列表、瞄准与朝向 |
| `QuestLog { quests: Vec<QuestRuntime> }` | 各悬赏状态（Available/Active/Completed/Claimed）与目标进度 |
| `KarmaLog { ledger: Vec<KarmaEntry> }` | 功德/业障流水账本（随存档持久化） |
| `DeadEnemies { ids: HashSet<u64> }` | 已死亡敌人的稳定 ID（切图/读档后不再刷新） |
| `DropRegistry { drops: HashMap<u64, DropSave> }` | 地面掉落的权威记录（按地图持久化） |
| `CurrentMap { id, grid, width, height }` | 当前地图与阻挡网格 |
| `Revision(u64)` | 视图修订号（每 tick +1） |
| `TimeAccum { accum: f64 }` | 实时步进的固定 tick 累加器 |
| `ToastThrottle(u64)` | “背包已满”提示节流（120 tick） |

地图切换（`spawn.rs::travel_to`）会销毁全部非玩家实体，按注册表重建 NPC/交互物/存活敌人/本地图掉落，并重置施法、遁术、状态、打坐。

## 5. 命令 / 事件 / 视图 / 存档 DTO 契约

**字段级权威契约见 `docs/BRIDGE.md`**（由桥接与模型代码维护，本文不复制全部字段）。要点：

- **命令** `Command`（`dhx-model/src/command.rs`，JSON 以 `type` 为标签）：`move{dx,dy}`、`aim{dx,dy}`、`cast{skill}`、`defend{on}`、`interact`、`pickup{drop}`、`equip{item}`、`unequip{slot}`、`use_item{item}`、`accept_quest{quest}`、`claim_quest{quest}`、`meditate{on}`。`CommandEnvelope` 额外带 `id`/`issuer`/`payload`，在 `Game::submit` 中封装（issuer 固定为玩家）。合法性在下一 tick 的执行阶段检查，失败产生 `error` 事件而非中断。
- **事件** `DomainEvent { event_id, tick, world_minute, kind: EventKind }`（`dhx-model/src/event.rs`，JSON `kind` 为标签）。事件只描述已发生事实，由模拟 `emit` 写入有界 `EventBus`；`drain_events(max)` 按 FIFO 取出。事件缓冲上限 4096，溢出丢弃最旧事件并计数（`overflow_dropped`，当前未暴露到视图）。
- **视图** `ViewSnapshot`（`dhx-model/src/view.rs`）：`revision, tick, map, map_name, calendar, calendar_text, player, entities, projectiles, drops, skills, inventory, equipment, quests, interact, flags`。`MapView` 在地图切换后通过 `get_map` 获取。视图只读、每次 `get_view` 重建（M1 规模下可接受；尚无增量视图）。
- **存档 DTO** `SaveData`（`dhx-model/src/save.rs`，`SAVE_SCHEMA_VERSION = 1`）：`save_schema, game_version, content_digest, world_seed, tick, world_minute, calendar, player(PlayerSave), quests, dead_enemies, drops, next_entity_id, next_event_id, karma_ledger`。不包含 ECS 句柄、渲染缓存、冷却/施法/遁术/状态、`TimeAccum`、命令队列。
- **错误**：`SimError`（`dhx-sim/src/error.rs`）带稳定机器码：`invalid_profile`、`unknown_map`、`invalid_save`、`queue_full`、`missing_definition`；`SaveError`（`dhx-save`）：`invalid_slot`、`not_found`、`io_error`、`corrupt_manifest`、`checksum_mismatch`、`unsupported_schema`、`content_digest_mismatch`、`payload_too_large`、`serialize_error`、`all_generations_corrupt`。

## 6. 确定性设计

### 6.1 随机数：blake3 派生 + SplitMix64（v1）

`dhx-model/src/rng.rs`：

```text
stream(world_seed, domain, a, b):
  digest = blake3(b"dhx-rng-v1" || world_seed.to_le_bytes() || domain.as_bytes()
                  || a.to_le_bytes() || b.to_le_bytes())
  state  = u64::from_le_bytes(digest[0..8])
next_u64(): SplitMix64(state)   // 增量 0x9E3779B97F4A7C15，固定混合常数
below(bound): ((next_u64() >> 32) * bound) >> 32   // 乘高位，无拒绝循环
chance_bp(bp): bp >= 10000 恒真；否则 below(10000) < bp
```

- 算法版本：`RNG_ALGORITHM_VERSION = 1`，哈希输入带版本前缀 `dhx-rng-v1`；更改算法必须升版本并视为回放不兼容。
- 每个随机用途使用独立流派生，互不消耗序列（当前域）：

| domain | 输入 `(a, b)` | 用途 |
|---|---|---|
| `"loot"` | `(敌人稳定 ID, 掉落条目序号)` | 敌人死亡掉落判定与数量/落点抖动 |
| `"crit"` | `(tick, 敌人稳定 ID ^ 来源 ID)` | 玩家攻击敌人时的暴击判定 |
| `"status"` | `(tick, 敌人稳定 ID)` | 对敌人施加状态（中毒/灼烧）的概率判定 |
| `"pstatus"` | `(tick, 0)` | 对玩家施加状态的概率判定 |

### 6.2 状态哈希与回放

- `Game::state_hash()` = `blake3(serde_json::to_vec(&Game::snapshot()))` 的十六进制字符串（对 `SaveData` 的规范序列化结果取哈希；不含 `revision`、`updated_at_unix`、ECS 句柄）。
- 回放 = 相同 seed + 相同内容 digest + 相同命令序列（当前由 `dhx_sim::bot::Bot` 生成）；`fixtures/m1.replay.json` 记录期望的 `state_hash`/`karma`/`copper`/`ticks`，`dhx replay --verify-hash` 逐项校验。
- 实测：标准验收角色（林青/修仙世家/18/木灵根/根骨 60 其余 50）、seed 2026 下，`cargo test`、`dhx simulate`、`dhx replay --verify-hash` 得到相同哈希 `97d038129db1b67439085c8e35a3e29632c1b88c888c5ae968ba34537778191b`（karma 30、copper 484、ticks 6356），且存档→`Game::from_save` 重建后哈希不变。
- 不受确定性约束的输入：`dhx-save` 的 `manifest.updated_at_unix`（系统时钟，仅元数据）、Godot 渲染/动画/插值。
- **跨平台一致性未实测**（目前只在 Windows x86_64 验证）；不同内容 digest 的存档会被 `Game::from_save` 拒绝（`invalid_save`）。

## 7. 坐标、碰撞与几何

- 逻辑坐标：整数定点，`TILE_UNITS = 1000` 子单位 = 1 格；渲染 1 格 = 32 px（`MapDef.tile_size_px`，默认 32）→ 屏幕像素 = 子单位 × 32 / 1000。`Pos { x: i32, y: i32 }`、`Vec2 { x: i32, y: i32 }`，负坐标用 `div_euclid` 映射到格子。
- 距离：`dist_sq` 用 `i64`；`dist` 用整数 `isqrt`（无浮点）；方向向量归一化到长度 1000（整数截断）；对角输入按 707/1000 缩放。
- 玩家移动速度基础 48 子单位/tick（`derived_stats`：`48 + bonus.move_speed`），格挡时 ×60%。
- **圆形 vs 阻挡格**（`util.rs::circle_collides`）：把圆 `(pos, radius)` 与所覆盖格子的 AABB 做最近点距离平方比较（`< r²` 视为碰撞）；出界视为碰撞。阻挡地形：`water`、`tree`、`rock`、`wall`（`TileKind::is_blocked`）。M1 无实体间碰撞（玩家/敌人可重叠）。
- **子步进与沿墙滑动**（`util.rs::move_circle`）：位移长度按每步最多 100 子单位拆分为 `ceil(len/100)` 步；每步整体位移若碰撞，则依次尝试仅 x、仅 y 分量实现滑动。玩家移动、遁术、首领冲锋使用 `move_circle`。
- **扇形近战**（`util.rs::in_arc`）：`dot * 10000 >= cos(arc/2)_bp * |d| * |aim|`；`cos_deg_bp` 用 `f64::cos` 后四舍五入到万分之一（基点），注释说明该舍入用于规避平台 libm 末位差异；`cos_deg_bp` 是核心逻辑中唯一使用浮点的地方。命中距离判定：`pos.dist(target) <= range + target.radius`。
- **弹道**：每 tick 位移 `dir`（长度 = 配置 `speed`，子单位/tick；青元剑气 250、赤炎火球 190、毒藤妖弹道按配置），用 `circle_collides` 检测地形；单 tick 位移小于 1 格（1000），不会穿透整格阻挡。命中用圆-圆距离：`dist <= radius + 目标半径`。爆炸用 `aoe_radius + 目标半径`。
- 交互距离 1300 子单位内取最近的可交互物（悬赏板/传送点/NPC）；拾取半径 650 子单位。

## 8. 存档事务（dhx-save）

目录布局（`SaveStore::new(root)`，桥接传入 Godot `user://saves` 的绝对路径）：

```text
<root>/slots/slot_<1..3>/
    manifest.json          # 当前清单（DHXSAVE1）
    manifest.prev.json     # 上一次有效清单（回退用）
    generations/<gen>/world.json   # 不可变 JSON 负载
```

常量：`SLOT_COUNT = 3`、`MANIFEST_MAGIC = "DHXSAVE1"`、`MAX_PAYLOAD_BYTES = 16 MiB`、`KEEP_GENERATIONS = 2`、`SAVE_SCHEMA_VERSION = 1`。

### 8.1 保存流程（`SaveStore::save`）

1. 校验槽位 1–3；`SaveData` 序列化为 JSON，超过 16 MiB 拒绝（`payload_too_large`）；计算 blake3 十六进制哈希。
2. 新世代号 = `max(已有世代目录号, 当前 manifest.generation) + 1`；创建 `generations/<gen>/`，以「写同目录 `.tmp` → `sync_all` → `rename`」原子写入 `world.json`。
3. 生成 `SlotManifest`（`magic, slot, save_schema, game_version, content_digest, world_seed, tick, calendar, generation, payload_len, hash, updated_at_unix, summary`）。
4. 若 `manifest.json` 存在，先原子写入 `manifest.prev.json`（复制当前清单字节）；再原子替换 `manifest.json`。
5. 清理旧世代，只保留最新 2 个。任一步失败都保留旧清单与旧世代，不破坏已有存档。

### 8.2 读取流程（`SaveStore::load`）与回退

- 依次尝试 `manifest.json`、`manifest.prev.json`。对候选清单校验：magic、槽位一致、`save_schema == 1`、`payload_len <= 16 MiB`；读取对应 `generations/<gen>/world.json`，校验字节长度、blake3 哈希、JSON 解析、负载 `save_schema`/`world_seed`/`tick`/`content_digest` 与清单一致。
- 最新清单/负载任一校验失败 → 自动回退上一代，返回 `used_fallback = true`；两代都损坏 → `all_generations_corrupt`，**不覆盖**原文件。
- `list()`：固定返回 3 个槽位；清单不可解析时标记 `corrupt = true` 而不隐藏。`inspect(slot)`：只读校验当前 manifest 指向负载的校验和，并列出保留的世代号。
- 读档后 `Game::from_save` 还会校验 `save_schema` 与 `content_digest == registry.digest`（不匹配 → `invalid_save`），并按 `DeadEnemies`/`DropRegistry` 重建地图实体。

### 8.3 当前边界与已知问题

- 原子性依赖单文件 `rename`：Windows 上未对父目录做 fsync（`#[cfg(unix)]` 才同步目录）；`manifest.prev.json` 与 `manifest.json` 两次替换之间进程崩溃的窗口未做日志化恢复（只能回退到旧清单指向的上一代）。
- `SaveError::ContentDigestMismatch` 已定义但当前未被 `SaveStore` 返回；内容不一致实际由 `Game::from_save` 报 `invalid_save`。
- `SlotManifest.summary.realm_label` 目前固定写为 `"凡人"`；`summary.map_name` 存的是地图 ID（如 `map.shidengdu`）而非显示名。
- `SaveData` 未保存冷却、施法、遁术、状态、`TimeAccum`、命令队列与护盾过期 tick；读档后这些重置。特别是 `shield` 数值虽保存，但 `shield_expires_tick` 恢复为 0，读档后第一次 `sys_player_cast` 会把护盾清零。
- 尚无 schema 迁移代码（仅 schema 1）；内容变更导致 digest 变化后旧档会被拒绝。

## 9. GDExtension 桥接（dhx-godot）

- `dhx-godot` 产出 `cdylib`：Windows `dhx_godot.dll`，Linux `libdhx_godot.so`（Linux 路径已在 `.gdextension` 声明但未验证）。`godot/extensions/dhx.gdextension`：`entry_symbol = "gdext_rust_init"`、`compatibility_minimum = 4.7`、`reloadable = true`。
- 注册类 `GameSession`（基类 `RefCounted`），方法（`crates/dhx-godot/src/lib.rs`）：`version()`、`setup(data_dir, saves_root)`、`creation_options()`、`new_game(seed, profile_json)`、`load_game(slot)`、`enqueue_command(cmd_json)`、`step(delta)`、`get_view()`、`get_map()`、`drain_events(max)`、`request_save(slot)`、`list_slots()`、`inspect_slot(slot)`、`is_loaded()`、`state_hash()`、`shutdown()`。
- **全部入参/返回值是 JSON 字符串**（`step` 返回 int，`is_loaded` 返回 bool，`version`/`state_hash` 返回字符串，`shutdown` 无返回）。GDScript 解析 JSON 后所有数字是 float，整数需 `int()` 转换（ADR-007）。
- 错误统一为 `{"ok":false,"error":{"code","message"}}`；`get_view` 无会话时返回 `{}`，`get_map` 无会话时返回 `{}`，`drain_events` 无会话时返回 `[]`。
- `step(delta)` 内部调用 `Game::advance_realtime`（单次上限 0.25 s / 15 tick）；会话状态全部留在 Rust 侧，Godot 只做输入采样、渲染与 UI。
- 注意：`version()` 方法存在于源码并被 `godot/tests/smoke.gd` 使用，但 `docs/BRIDGE.md` 的方法表未列出（该文档不在本次修改范围）。
- 内容加载：`setup` 读取 `data_dir`（Godot 侧传 `ProjectSettings.globalize_path("res://data")`），存档根由 Godot 传入（如 `user://saves`）。`godot/data/*.toml` 是 `data/*.toml` 的同步副本，由 `scripts/sync_data.ps1` 维护。

## 10. Godot 视图层（godot/）

### 10.1 脚本与职责

| 脚本 | 职责 |
|---|---|
| `scripts/main.gd` | 根控制器（`scenes/main.tscn` 根节点）：`GameSession.new()` + `setup(res://data, user://saves)`；注册输入动作 `dhx_move_up/down/left/right`、`dhx_attack`、`dhx_defend`；主菜单 / 建角 / 游戏屏切换；对外方法 `get_session/get_menu_screen/get_creation_screen/get_game_screen/is_game_active/start_new_game/show_main_menu/open_creation/open_menu_load` |
| `scripts/theme.gd` | 宣纸墨色+玉/古铜主题（`make_theme`）、控件工厂（`label/paper_label/button/vbox/hbox/panel/row_panel/separator`）、锚点布局辅助（`place_top_left/top_right/top_center/bottom_center/bottom_left`）、品质/五行/加成/日期/任务状态文案 |
| `scripts/backdrop.gd` | 主菜单/建角的水墨山峦背景（`_draw` 程序化绘制） |
| `scripts/creation.gd` | 建角表单：姓名（LineEdit）、年龄、出身 5 选 1、灵根（单/双/天 + 五行）、属性分配（基础 50 + 10 点池）、随机开局；`validate()` 与后端同规则；`build_profile()` 产出 `CharacterProfile` JSON；信号 `submitted(seed, profile)` / `back_requested` |
| `scripts/world_view.gd` | 世界自绘：地形（`get_map()` 的 tiles+legend，32px/格）、实体（敌人/NPC/交互物，血条、状态、预警圈/线）、玩家、弹道、掉落、飘字、爆炸/警告特效、准星；相机跟随与边界夹取；怪物贴图经 `_try_load` 可选加载，缺失回退形状绘制 |
| `scripts/hud.gd` | HUD：姓名/境界/灵根、气血/灵力/护盾条、铜钱/功德、状态行、日历与地图名、任务追踪、首领血条、5 技能栏、交互提示、toast（最多 5 条）、受击红晕、身死遮罩 |
| `scripts/skill_slot.gd` | 单个技能槽控件（`update_from(skill, mp)`；冷却/灵力不足/可用三态） |
| `scripts/panels.gd` | 模态面板：存读档（3 槽摘要 + 保存/读取按钮 + 消息行）、行囊与装备（装备槽 + 行囊列表 + 属性摘要）、悬赏（状态/目标/奖励/接取/领奖按钮，`can_accept`/`can_claim` 禁用与原因）、NPC 对话、暂停菜单、结算面板；通过信号把意图交给 `main.gd`/`game.gd`；`refresh(view)` 按签名（任务/位置状态、行囊/装备/攻击）决定是否重建，避免每 tick 重建导致点击丢失 |
| `scripts/game.gd` | 游戏屏：每帧 `_handle_held_input`（WASD→`move`、右键→`defend`、鼠标位置→`aim`；鼠标位置取自 `_input` 的 `InputEventMouseMotion.position`）→ `session.step(delta)` → `get_view()` → 更新世界与 HUD → `drain_events(64)` 逐事件翻译为飘字/toast/预警/面板；`_unhandled_input` 处理 Q/E/R/F/Space/G/Z/I/M/K/Esc/左键；面板打开时屏蔽角色输入但世界继续，暂停菜单冻结模拟；存读档经桥接并重建画面 |

### 10.2 输入与坐标约定

- 屏幕像素 ↔ 世界子单位：`px = sub × 32 / 1000`；`world_view.screen_to_world_px(screen) = screen + _camera`；`game.gd` 以「鼠标世界坐标 − 玩家世界坐标」作为 `aim` 向量（任意长度，Rust 侧归一化）。
- 按住语义：`move`/`defend` 只在状态变化时发送；松开或打开面板时发送归零/关闭。
- 面板与暂停：面板打开 → 屏蔽角色输入（发送 move 0,0、取消格挡/打坐），世界继续推进；暂停菜单 → `paused = true`，`_process` 不再调用 `step`，tick 冻结；关闭暂停恢复并重新发送当前按住状态。

### 10.3 验证脚本

| 脚本 | 说明 |
|---|---|
| `godot/tests/smoke.gd` | 无头桥接冒烟：扩展加载、`setup`、`new_game`、视图字段、命令与 `step`、`get_map`、`request_save`/`list_slots`/`load_game`、`drain_events` |
| `godot/tests/ui_smoke.gd` | 无头 UI 冒烟：实例化 `main.tscn` → 主菜单 → 建角 → `start_new_game` → 世界/HUD/面板存在 → 各面板开关 → 存读 → toast |
| `godot/tests/e2e_play.gd` | 窗口实机端到端：经 `Input.parse_input_event` 注入真实鼠标/键盘事件，走完闭环（建角→接榜→过桥→黑风林战斗→首领→返村领奖→装备→存槽 1→暂停回主菜单→读档恢复），全程截图到 `artifacts/screenshots/` |

### 10.4 无头验证前置条件

首次在无 `.godot/` 缓存的干净检出上，必须先 `Godot_v4.7.2-stable_win64_console.exe --headless --path godot --import`（生成 `.godot/extension_list.cfg` 并注册 `GameSession`），之后 `--headless --script` 才能解析到扩展类。

<!-- APPEND -->



