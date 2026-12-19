# 验收矩阵（ACCEPTANCE）

> 对照设计稿 §0.1「首个可玩验收」逐项列出验收方法、证据位置与当前结论。
> 结论观测时点：2026-12-19，M1（v0.1.0）与 M3（v0.2.0）开发完成时。复跑命令见各节。

## 1. 首个可玩闭环（设计稿 §0.1）

| # | 验收项 | 验收方法 | 证据 | 结论 |
|---:|---|---|---|---|
| 1 | 创建人物（姓名/出身/年龄/灵根/属性分配） | 实机窗口：点击「新游戏」，键入姓名、选出身「修仙世家」、选木灵根、点 ＋ 分配根骨 5 点、点击「踏入大荒」 | `godot/tests/e2e_play.gd` 日志（键入姓名、档案、校验、进入游戏）；`crates/dhx-model` `character.rs` 单元测试；`godot/tests/ui_smoke.gd` | **通过** |
| 2 | 石灯渡接榜 | 实机：WASD 走到悬赏板（`interact.kind == "bounty_board"`），按 G 打开悬赏面板，点击「接取悬赏」，任务状态 `active` | `e2e_play.gd`；`crates/dhx-sim/tests/gameplay.rs::quest_accept_requires_bounty_board`（不在板前被拒） | **通过** |
| 3 | 黑风林战斗 | 实机：走到石桥东端传送点按 G 切图到 `map.heifenglin`，真实按键 Q/E/R/F、鼠标瞄准与左键普攻清怪 | `e2e_play.gd`（waypoint 日志、attempt 日志）；`crates/dhx-sim/src/bot.rs` 无头回放；`crates/dhx-cli` `simulate`（14 次击杀） | **通过** |
| 4 | 拾取并穿戴 | 实机：行囊（I）面板点击「装备」；自动拾取掉落；`view.equipment` 槽位被填充 | `e2e_play.gd`（「行囊面板中点击『装备』」「装备后属性/装备槽更新」）；`gameplay.rs::equip_and_unequip_update_derived_stats`；`bot` 报告 6 件装备 | **通过** |
| 5 | 击败首领获 30 功德 | 实机：在黑风林击杀 `enemy.boss.wolf_king`；`view.player.karma >= 30` | `e2e_play.gd`（「击败首领获得功德 (karma=30)」）；`dhx-sim/tests/acceptance.rs`（`report.karma >= 30`）；`dhx simulate` 报告 | **通过** |
| 6 | 返回领奖 | 实机：走回石灯渡悬赏板按 G，点击「领取奖赏」，弹出结算面板；任务状态 `claimed`；获得铜钱 120 + 回气丹×2 | `e2e_play.gd`（结算面板、claimed、回气丹、功德累计 30）；`dhx simulate`（copper 484、quest_claimed=true） | **通过** |
| 7 | 三槽存档 | 实机：按 K 打开存读档面板，点击槽位 1「保存」；`list_slots` 槽位 1 `exists=true` | `e2e_play.gd`；`crates/dhx-save/tests/store.rs`（三槽独立、非法槽拒绝、世代回退、全坏不覆盖）；`dhx inspect-save` | **通过** |
| 8 | 重开恢复 | 实机：Esc 暂停 →「返回主菜单」→「读取存档」→ 槽位 1「读取」；恢复姓名、铜钱、功德、任务状态 claimed、地图、已穿戴装备、时间线 | `e2e_play.gd`（6 条读档断言全过）；`crates/dhx-sim/tests/gameplay.rs::save_snapshot_roundtrip_preserves_hash`（`state_hash` 严格相等）；`dhx simulate` `reload_verified=true` | **通过** |

## 2. 工程门禁（AGENTS.md §14）

| 检查 | 命令 | 结论 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | 通过 |
| 编译 | `cargo check --workspace --all-targets --locked` | 通过 |
| 静态检查 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| 测试 | `cargo test --workspace --locked` | 通过（见 `docs/TEST_REPORT.md` 计数） |
| 发布构建 | `cargo build --workspace --release --locked` | 通过 |
| 桥接冒烟（无头） | `Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd` | 0 failures |
| UI 冒烟（无头） | `… --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd` | 0 failures |
| 主场景空转（无头） | `… --headless --path godot --quit-after 180` | 无脚本错误 |
| 实机端到端（窗口+真实输入+截图） | `… --path godot --script res://tests/e2e_play.gd` | 见 `docs/TEST_REPORT.md` 与 `artifacts/screenshots/` |
| 确定性回放 | `cargo run -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash` | 通过（state_hash/karma/copper/ticks 一致） |

## 3. 未验收 / 未执行项

| 项 | 原因 |
|---|---|
| Linux x86_64 构建与运行 | 本机仅 Windows；设计稿要求正式发行支持 Linux，本轮未验证（不宣称支持） |
| Web（Wasm）试玩 | 未做 gdext Wasm 探针；设计稿 §11.1 的 M0 Web 探针未执行，记为 P1 风险 |
| 手柄/辅助瞄准/触控 | 设计稿 §3.1 列为 M10/后续 |
| 性能基线（帧预算 p95、10000 NPC 压测） | M11；尚无 bench 数据 |
| cargo audit / deny / Miri | 外部工具未安装；无业务 unsafe（仅 gdext 初始化入口） |
| 旧卷迁移 R0–R3 | 本仓库无旧版 Godot 源码与存档，未执行 |
| 视觉回归自动对比 | 截图已采集（`artifacts/screenshots/`），人工目视复核未在本会话内进行（当前会话模型不支持读图），仅做了像素统计（非空白/尺寸正确） |


## 5. M3 修炼与突破验收（v0.2.0，2026-12-19 追加）

| # | 验收项 | 验收方法 | 证据 | 结论 |
|---:|---|---|---|---|
| 1 | 打坐获得修为 | 模拟集成：`Meditate{on}` + 1800 tick（30 秒）→ 凡人自动升入炼气并产生 `RealmAdvanced` | `crates/dhx-sim/tests/cultivation.rs::meditating_gains_cultivation_and_auto_advances` | **通过** |
| 2 | 未圆满不可冲关 | `Command::Breakthrough` 在修为不足时返回 `cultivation_not_full` 错误事件 | `cultivation.rs::breakthrough_requires_full_and_major_step` | **通过** |
| 3 | 闭关批量推进时间与修为 | `AdvanceWorld{days:10}` → 世界分钟前进、年龄增长、修为推进（遇可冲关提前结束） | `cultivation.rs::retreat_advances_world_time_and_cultivation`、`retreat_stops_when_breakthrough_ready` | **通过** |
| 4 | 修为圆满停在炼气九层并标记可冲关 | 闭关 400 日 → `realm=qi_refining`、`is_full`、`needs_breakthrough`、`can_breakthrough`、`RetreatFinished{reason:breakthrough_ready}` | `cultivation.rs::retreat_stops_when_breakthrough_ready` | **通过** |
| 5 | 冲关成功：筑基前期、耗日 14 日、寿元 250 | `Command::Breakthrough` → `foundation/前期`、世界分钟 +14 日、`lifespan_years=250` | `cultivation.rs::breakthrough_attempt_resolves_and_advances_time` | **通过** |
| 6 | 存档往返保持修炼状态 | `snapshot`（schema 2）→ `Game::from_save` → `state_hash` 严格相等且境界/寿元一致 | `cultivation.rs::save_roundtrip_preserves_cultivation`、`dhx-cli` `reload_verified=true` | **通过** |
| 7 | 寿元耗尽坐化只触发一次 | 闭关 70 年 → `PlayerDied{寿元耗尽}` 至多一次（若中途升境则不死） | `cultivation.rs::lifespan_death_fires_once_when_age_reaches_limit` | **通过** |
| 8 | 实机：C 面板 → 闭关 → 冲关 | 窗口 E2E：按 C 打开修炼面板 → 点「闭关 90 日」→ 炼气九层圆满 → 点「冲关！」→ 境界变筑基前期 | `godot/tests/e2e_play.gd`（54 PASS / 0 FAIL / 25 截图，含 `23_cultivation_panel`、`24_cultivation_breakthrough_ready`、`25_cultivation_breakthrough_result`） | **通过** |
| 9 | 安装包携带 M3 内容 | v0.2.0 安装包安装到自定义目录 → `--headless -- --selftest` → `DHX_SELFTEST_OK`（digest `7d7130ca…`）→ 卸载干净 | `docs/RELEASE.md` §5 | **通过** |

**M3 未做 / 未验证**：天劫与心魔（M9）；突破材料配方（规则字段 `breakthrough_material` 预留未启用）；丹药/心法加成；境界对战斗数值的加成；`CultivationLog` 持久化；v0.1.0 旧档迁移；Linux 桌面图形实机。

## 4. 验收复跑（PowerShell）

```powershell
.\scripts\check.ps1          # fmt + check + clippy + test + release + 同步数据/扩展 + Godot 冒烟
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd   # 实机端到端
```