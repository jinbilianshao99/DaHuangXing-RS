# 研发路线（ROADMAP）

> 依据设计稿 §15 的 M0–M12 顺序，按 2026-12-19 实际状态标注。状态口径：**已完成 / 已实现待实机复验 / 进行中 / 未开始**。

## 当前状态总览

| 里程碑 | 目标 | 状态 | 说明 |
|---|---|---|---|
| M0 | 需求分析、技术选型、工程初始化 | **已完成** | 工程/工具链/内容骨架/桥接探针/素材与许可登记 |
| M1 | 首个可玩垂直切片（设计稿 §0.1 闭环） | **已实现，验收通过（v0.1.0）** | 见下方 M1 清单与 `docs/ACCEPTANCE.md` |
| M2 | 战斗扩展（技能组合、五行、≥2 种可玩打法） | 未开始 | 需在 M1 验收后启动 |
| M3 | 修炼与突破（境界/寿元/突破状态机/闭关） | **已实现并验收（v0.2.0）** | 打坐/闭关/冲关/寿元/静室灵脉；未实现：渡劫心魔（M9）、材料配方（可选规则字段已留）、寿元死亡完整结算 |
| M4 | 开放世界（Chunk/生成/秘境/世界时间批量推进） | 未开始 | 设计稿 §1.1、§4 |
| M5 | NPC 自主生态、关系与历史 | 未开始 | 设计稿 §5；M1 仅有静态 NPC 对话 |
| M6 | 宗门与势力经营 | 未开始 | 设计稿 §6 |
| M7 | 因果、战争与动态剧情 | 未开始 | 设计稿 §8、§9；M1 仅有功德账本与单悬赏 |
| M8 | 经济、交易、生产、洞府、阵法、驭兽 | 未开始 | 设计稿 §7 |
| M9 | 天劫与飞升结局 | 未开始 | 设计稿 §8 |
| M10 | 内容与美术（数量目标、国风视觉、音频） | 未开始 | 设计稿 §10、§14；当前为像素风原型占位素材 |
| M11 | 稳定与性能（10000 NPC、基准、压测） | 未开始 | 设计稿 §11.5 |
| M12 | 发布（Linux/Windows 包、Web 决策、清单） | 未开始 | 设计稿 §14 |

## M0 已完成事项

- 需求：`REQUIREMENTS.md`（按工作区模板补全，含 M1 范围与验收标准）。
- 工具链：`rust-toolchain.toml`（1.100.1 + rustfmt/clippy）、`Cargo.toml`（workspace，edition 2024，resolver 3）、`Cargo.lock` 已生成。
- 环境：Godot 4.7.2-stable 便携版下载到 `tools/godot/`（`.gitignore` 忽略）；`godot` crate 0.5.6 + `api-4-7` 编译探针通过；无头加载扩展成功。
- 桥接契约：`docs/BRIDGE.md` 冻结（14 个方法、命令、视图、事件、地图、存档目录）。
- 素材：稀疏克隆并导入两包，`docs/ASSETS.md` 登记来源/许可/核实等级/排除清单。
- 脚本：`scripts/gen_maps.py`（生成并校验两张地图 TOML）、`scripts/sync_data.ps1`、`scripts/build_extension.ps1`、`scripts/check.ps1`、`scripts/run_godot.ps1`。

## M1 已实现清单（代码事实）

| 能力 | 位置 | 状态 |
|---|---|---|
| 强类型 ID/几何/五行/境界/角色档案 | `crates/dhx-model` | 已完成，17 项单元测试 |
| 确定性随机 `DetRng` | `crates/dhx-model/src/rng.rs` | 已完成 |
| 命令/事件/视图/存档 DTO | `crates/dhx-model/src/{command,event,view,save}.rs` | 已完成 |
| 内容加载与校验（5 TOML、BFS 可达性、digest） | `crates/dhx-content` | 已完成，4 项测试 |
| 60Hz 固定 tick、11 个串行系统、命令队列 | `crates/dhx-sim/src/{game,systems,components}.rs` | 已完成 |
| 移动/碰撞/扇形/弹道/状态/护盾/遁术/暴击 | `crates/dhx-sim/src/{util,rules,systems}.rs` | 已完成 |
| 4 敌人 AI（近战/远程/突袭/首领三招式+召唤） | `systems.rs::sys_enemy_ai` | 已完成 |
| 掉落/背包 30 格/装备槽/消耗品/属性派生 | `systems.rs`、`rules.rs`、`view.rs` | 已完成 |
| 悬赏接取/进度/领奖（幂等、需在悬赏板前） | `systems.rs::{accept_quest,claim_quest,update_quest_progress}` | 已完成 |
| 功德/业障账本与事件 | `KarmaLog`、`sys_deaths` | 已完成 |
| 死亡回村（损失 10% 铜钱、半血复活） | `sys_deaths` | 已完成 |
| 三槽原子存档、两代轮换、校验、回退 | `crates/dhx-save` | 已完成，6 项测试 |
| 无头验收脚本玩家（真实命令 API） | `crates/dhx-sim/src/bot.rs` | 已完成 |
| CLI `validate/simulate/replay/inspect-save` | `crates/dhx-cli` | 已完成，9 项测试，`fixtures/m1.replay.json` |
| GDExtension 桥 `GameSession` | `crates/dhx-godot`、`godot/extensions/dhx.gdextension` | 已完成，`godot/tests/smoke.gd` 0 失败 |
| Godot 工程与 UI（9 个脚本） | `godot/scripts/*.gd`、`godot/scenes/main.tscn` | 已完成，`ui_smoke.gd` 0 失败 |
| 实机窗口端到端（真实输入事件+截图） | `godot/tests/e2e_play.gd` | 已完成，见 `docs/TEST_REPORT.md` |

## M2+ 依赖关系（简述）

- M2 依赖 M1 的战斗数值与技能执行器稳定；扩展技能组件（Beam/Summon/Heal/Teleport/Channel）与五行连携。
- M3 依赖 M1 的世界时钟（`ClockRes.world_minute`）与 `Calendar`；需要 `AdvanceWorld{duration,reason}` 批量推进。
- M4 依赖 M3 的时间推进与 M1 的地图网格；引入 Chunk、生成器版本、探索位图。
- M5 依赖 M4 的 LOD/时间推进与稳定实体 ID；引入 Utility AI、关系稀疏图、谣言传播。
- M6/M7 依赖 M5 的 NPC/宗门成员与账本；战争宏观/战术双层结算。
- M8 依赖 M6 的市场与物流；生产共享配方执行器。
- M9 依赖 M3 的境界与 M7 的因果账本（功德/业障）。
- M10–M12 贯穿各里程碑的内容、性能与发布门禁。

## 风险与开放项

1. **素材许可**：`dungeon/`（Pixel_Poem）禁止再分发；公开仓库/发行前必须移除或替换（ADR-012）。
2. **Linux/Web 未验证**：核心 crate 无平台 API，但未做 Linux 构建与 Wasm 探针（设计稿 §11.1 要求 Web 探针在 M0 决定策略，本轮未执行）。
3. **性能基线缺失**：尚无 bench/压测数据，`docs/TEST_PLAN.md` 已列待补项。
4. **M1 不含旧档迁移**：仓库无旧版源码/存档，未执行设计稿 §0.2 的 R0–R3。