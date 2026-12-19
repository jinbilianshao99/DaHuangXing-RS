# 测试计划（TEST_PLAN）

> 分层测试策略、现有用例与运行命令；未执行项与原因。观测时点 2026-12-19。

## 1. 分层与现状

| 层级 | 目标 | 现有用例 / 文件 | 运行命令 | 状态 |
|---|---|---|---|---|
| 单元测试 | 纯逻辑与规则（ID/几何/五行/角色校验/随机/伤害公式/碰撞/扇形/内容校验/存档/境界阶梯与修炼规则） | `dhx-model` 22 项（含 M3 `realm::tests` 3、`cultivation::tests` 2）；`dhx-sim` 6 项（`rules.rs`、`util.rs`） | `cargo test -p dhx-model -p dhx-sim --lib` | 已执行通过 |
| 内容集成测试 | 真实 `data/*.toml` 全量校验、摘要稳定与敏感、重复 ID、缺失引用 | `crates/dhx-content/tests/load_data.rs` 4 项 | `cargo test -p dhx-content` | 已执行通过 |
| 存档故障注入 | 往返、三槽独立、非法槽、最新负载损坏回退、清单损坏回退、两代全坏不覆盖、inspect | `crates/dhx-save/tests/store.rs` 6 项 | `cargo test -p dhx-save` | 已执行通过 |
| 玩法集成 | 初始状态、接榜需在板前、穿脱改变派生属性、快照往返哈希一致、内容摘要篡改拒绝、同 seed 回放一致、死亡回村 | `crates/dhx-sim/tests/gameplay.rs` 7 项 | `cargo test -p dhx-sim --test gameplay` | 已执行通过 |
| 修炼集成（M3） | 初始凡人状态、打坐自动精进、冲关前置校验、闭关推进时间/修为、闭关在可冲关时提前结束、冲关成功与耗日/寿元、存档往返、寿元耗尽只触发一次 | `crates/dhx-sim/tests/cultivation.rs` 8 项 | `cargo test -p dhx-sim --test cultivation` | 已执行通过 |
| 境界阶梯（M3） | `Realm+Stage` 合法组合、`next_breakthrough` 走完 25 步到化神圆满、标签 | `crates/dhx-model/src/realm.rs` 单元 3 项（含在 22 项内） | `cargo test -p dhx-model` | 已执行通过 |
| 验收场景（无头） | 用真实命令 API 跑完整闭环（接榜→黑风林→拾取穿戴→首领→30 功德→领奖） | `crates/dhx-sim/tests/acceptance.rs`（`Bot::run_acceptance`） | `cargo test -p dhx-sim --test acceptance` | 已执行通过 |
| CLI 端到端 | 4 命令退出码与输出、fixture 回放校验、篡改检测、inspect-save | `crates/dhx-cli/tests/cli.rs` 9 项 | `cargo test -p dhx-cli` | 已执行通过 |
| 确定性回放 | `fixtures/m1.replay.json` 哈希/karma/copper/ticks 校验 | `fixtures/m1.replay.json` | `cargo run -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash` | 已执行通过 |
| 桥接冒烟（无头 Godot） | 扩展加载、建局、命令、步进、视图、地图、存读、事件 | `godot/tests/smoke.gd` | `Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd` | 已执行 0 失败 |
| UI 冒烟（无头 Godot） | 主菜单→建角→新游戏→世界/HUD/面板存在→面板开关→存读→toast | `godot/tests/ui_smoke.gd` | `… --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd` | 已执行 0 失败 |
| 主场景空转 | 无头运行主场景 180 帧无脚本错误 | `godot/scenes/main.tscn` | `… --headless --path godot --quit-after 180` | 已执行 |
| 实机端到端（窗口） | 真实渲染 + 真实输入事件（鼠标/键盘经 `Input.parse_input_event`）走完整闭环并截图 | `godot/tests/e2e_play.gd`、`artifacts/screenshots/*.png` | `Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd` | 已执行，结果见 TEST_REPORT |
| 质量门禁 | fmt / check / clippy -D warnings / test / release build | `scripts/check.ps1` | 同左 | 已执行通过 |

## 2. 属性测试 / 基准 / 浸泡（未执行）

| 项 | 设计 | 原因 |
|---|---|---|
| proptest 属性测试 | 对 `compute_damage`、`isqrt`、`move_circle`、`ContentRegistry` 做随机输入不变量 | 未引入 proptest（依赖精简，M2 视需要引入） |
| Criterion 基准 | `Game::step`、`snapshot`、`view`、`SaveStore::save/load` | M11；无数据 |
| 10000 NPC / 100 游戏年压测 | `dhx simulate --npcs` / `bench-world` | M5/M11 范围；M1 世界无持久 NPC 生态 |
| 长时间浸泡 | 连续运行 > 1 小时 | 未执行 |
| Linux / Wasm 目标测试 | `cargo check --target x86_64-unknown-linux-gnu`、wasm 探针 | 未安装交叉目标与 Wasm 模板 |

## 3. 本轮发现并修复的缺陷（回归记录）

1. **伤害公式分母少一个 10000**（`rules.rs::compute_damage`）：四个基点乘数只除了三个 10000，导致一次受击 105197。修复后 `rules.rs` 单元测试与 `acceptance.rs`、`gameplay.rs::death_respawns_in_village_with_copper_loss`、实机 E2E 均通过。
2. **读档后 `next_entity_id` 漂移**（`spawn.rs::spawn_map_entities`）：静态 NPC/交互物消耗 `IdAlloc`，使 `from_save` 后 `state_hash` 不一致。修复：静态对象使用保留 ID 段（`1_000_000_000+` / `1_100_000_000+`），由 `gameplay.rs::save_snapshot_roundtrip_preserves_hash` 与 CLI `reload_verified` 回归。
3. **悬赏面板每 tick 重建导致点击失效**（`godot/scripts/panels.gd`）：`refresh()` 比较的签名在构建后未写回，按钮在 press/release 之间被释放。修复：`open_quests` 构建时写入 `_quest_sig`；实机 E2E「点击接取悬赏后任务进行中」回归。
4. **GDScript 成员名 `ready` 与 Control 信号冲突**（`godot/scripts/skill_slot.gd`）：重命名为 `is_ready`。
5. **瞄准依赖 Viewport 缓存鼠标位置**（`godot/scripts/game.gd`）：改为在 `_input` 跟踪 `InputEventMouseMotion.position`，注入输入与真实鼠标行为一致。
6. **测试脚本缺陷**（非产品缺陷）：`acceptance` 机器人的装备循环同分来回换导致死循环（改为仅换更强）；`gameplay.rs` 中 `unwrap_err` 需要 `Game: Debug`（改 `match`）；`e2e_play.gd` 返回主菜单后访问已释放的 `game`（加 `is_instance_valid` 守卫）。