# 会话交接（HANDOFF）

> 写给下一个会话：读完本文即可恢复工作。观测时点 2026-12-19。

## 1. 项目当前状态

- 项目：`E:\Code\rust\DaHuangXing-RS`（git 仓库已初始化，本地提交，未推送远程；分支 `main`）。
- 版本 0.2.0，M3 修炼与突破 **已实现并验收通过**（cargo 63 测试 + Godot 无头 smoke/ui_smoke/selftest + 窗口实机 E2E 54 PASS/0 FAIL/25 截图）；M1 闭环保持在。
- 架构：Rust 权威核心（`dhx-model/content/sim/save`）+ GDExtension 桥（`dhx-godot`）+ CLI（`dhx-cli`）+ Godot 4.7.2 视图层（`godot/`）。详见 `docs/ARCHITECTURE.md`。

## 2. 最近一次开发内容

- 完成 M0（工程/工具链/内容/桥接探针/素材与许可）与 M1 全部代码、内容、UI、测试、文档。
- 关键修复：伤害公式分母；静态 NPC/交互物占用实体 ID 导致读档哈希漂移；悬赏面板每 tick 重建吞点击（含鼠标按下期间不重建）；GDScript `ready` 成员名冲突；瞄准改为跟踪 `InputEventMouseMotion.position`。
- 实机 E2E（`godot/tests/e2e_play.gd`）最终 0 FAIL / 48 PASS / 0 次点击重试 / 22 截图（首领战 attempt 0 完成，tick 5240）。

## 3. 关键文件与模块

> v0.2.0（M3）新增：`crates/dhx-model/src/cultivation.rs`（Cultivation/BreakthroughRecord/AdvanceBlock）、`crates/dhx-sim/src/cultivation.rs`（打坐/自动精进/冲关/闭关/寿元）、`data/cultivation.toml`（规则+静室+灵脉）、`crates/dhx-sim/tests/cultivation.rs`（8 项）。
> 修改：`crates/dhx-model/src/realm.rs`（Stage 阶梯）、`command.rs`/`event.rs`（Breakthrough/AdvanceWorld/新事件）、`save.rs`（schema 2）、`view.rs`（CultivationView）、`crates/dhx-sim/src/{components,game,systems,view}.rs`、`crates/dhx-save/src/lib.rs`（load_with_digest）、`crates/dhx-godot/src/lib.rs`（版本 0.2.0 + digest 校验）、`godot/scripts/{panels,game,hud}.gd`（C 面板）、`godot/tests/{smoke,ui_smoke,e2e_play}.gd`。

| 路径 | 作用 |
|---|---|
| `data/*.toml` | 内容定义权威来源（5 文件）；改后运行 `scripts/sync_data.ps1` |
| `scripts/gen_maps.py` | 生成 `data/maps.toml`（含可达性自检）；改地图改这里 |
| `crates/dhx-sim/src/game.rs` | `Game` 门面：new/from_save/submit/step/advance_realtime/view/map_view/snapshot/state_hash |
| `crates/dhx-sim/src/systems.rs` | 11 个固定顺序系统（命令/移动/施法/AI/弹道/状态/死亡掉落/拾取/打坐/时钟/修订） |
| `crates/dhx-sim/src/rules.rs`、`util.rs` | 纯规则（伤害/派生属性/装备加成）与几何（圆-格碰撞/滑动/扇形） |
| `crates/dhx-sim/src/bot.rs` | 无头验收脚本玩家（真实命令 API） |
| `crates/dhx-save/src/lib.rs` | 三槽 `SaveStore`（manifest/generations/校验/回退） |
| `crates/dhx-godot/src/lib.rs` | `GameSession` GDExtension 类（JSON 接口） |
| `crates/dhx-cli/src/*.rs` | 4 个 CLI 命令与退出码 |
| `docs/BRIDGE.md` | 桥接字段级契约（改桥/改 UI 前必读） |
| `godot/scripts/{main,game,panels,hud,world_view,creation,theme,backdrop,skill_slot}.gd` | Godot UI（程序化构建） |
| `godot/tests/{smoke,ui_smoke,e2e_play}.gd` | 桥接冒烟 / UI 冒烟 / 窗口实机 E2E |
| `fixtures/m1.replay.json` | 回放夹具（不要用 `simulate --out` 覆盖它） |
| `tools/godot/`、`artifacts/` | 便携版 Godot 与 E2E 截图（均被 `.gitignore` 忽略） |

## 3.1 发行与安装（追加）

- 发行包构建：`scripts/build_release.ps1`（导出 → `scripts/package_release.py` → NSIS/Linux 安装器 → 自检）；安装说明与验证见 `docs/RELEASE.md`。
- 导出预设：`godot/export_presets.cfg`（Windows Desktop / Linux，排除 `tests/*`，内嵌 PCK）。
- 安装器源码：`installers/windows/DaHuangXing-RS.nsi`、`installers/linux/installer_header.sh`、`installers/README-release.txt`、`installers/THIRD_PARTY_NOTICES.txt`。
- GitHub：`https://github.com/jinbilianshao99/DaHuangXing-RS`，Release `v0.1.0`。

## 4. 当前阻塞问题

无硬阻塞。待用户决策/外部条件：
1. `dungeon/` 素材许可（禁止再分发）——公开仓库或发行前必须处理。
2. Web 试玩是否继续（需 gdext Wasm 探针）或明确桌面先行。
3. 是否提供旧版 Godot 项目源码/存档以执行 R0–R3 迁移（目前未找到）。
4. 人工目视复核 UI 截图（本会话模型不支持读图）。

## 5. 最近一次真实验证结果（2026-12-19，本机）

- `cargo fmt --all -- --check` / `cargo check --workspace --all-targets --locked` / `cargo clippy --workspace --all-targets --locked -- -D warnings` / `cargo build --workspace --release --locked`：全部 exit 0。
- `cargo test --workspace --locked`：50 passed / 0 failed。
- `dhx validate`：digest `a371661c…e1e9e`；`dhx simulate --seed 2026`：ticks 6356、karma 30、copper 484、`reload_verified=true`；`dhx replay --verify-hash`：通过；`dhx inspect-save`：slot 1 gen 2、payload_verified true。
- Godot 无头：`smoke.gd` 0 failures、`ui_smoke.gd` 0 failures、主场景 180 帧无错误。
- Godot 窗口实机：`e2e_play.gd` 0 FAIL / 48 PASS / 22 截图（`artifacts/screenshots/`）。

## 6. 下一阶段具体任务

1. 人工试玩复核（窗口运行）与反馈收集。
2. 素材许可收口（替换 `dungeon/`）。
3. 启动 M2（战斗扩展）或 M3（修炼与突破）；开工前先读 `docs/DESIGN.md` §3 未做项与 `docs/ROADMAP.md` 依赖。
4. 若要做性能/平衡：引入 Criterion 与 `dhx balance`（设计稿 §13）。

## 7. 恢复工作命令

```powershell
cd E:\Code\rust\DaHuangXing-RS

# 1) 环境检查（Godot 便携版在 tools/godot/，不入库；缺失时重新下载 4.7.2-stable win64 解压到 tools/godot/）
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --version

# 2) 全量门禁（fmt/check/clippy/test/release + 同步 data + 构建扩展 + Godot 无头冒烟）
.\scripts\check.ps1

# 3) 单独运行各层
cargo test --workspace --locked
cargo run -p dhx-cli -- validate --data data
cargo run -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --import      # 干净检出首次必做
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd   # 窗口实机 E2E（约 4 分钟，截图写到 artifacts/screenshots/）

# 4) 运行游戏
.\scripts\run_godot.ps1
```

> 注意：`e2e_play.gd` 通过 `Input.parse_input_event` 注入真实输入事件并截屏；运行期间会弹出一个 1280×720 的 Godot 窗口约 4 分钟，结束自动关闭。若中途失败可用 `tasklist | grep -i godot` 找 PID 后 `taskkill /PID <pid> /F` 清理。