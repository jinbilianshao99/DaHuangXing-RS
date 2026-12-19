# 测试报告（TEST_REPORT）

> 观测时点：2026-12-19（本机 Windows x86_64，rustc 1.100.1，Godot 4.7.2-stable，NVIDIA RTX 3060 / OpenGL 3.3）。所有结论来自当次真实命令输出，不沿用历史计数。

## 1. 质量门禁（`cargo` 系列）

| 检查 | 命令 | 结果 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | 通过（exit 0） |
| 编译（全目标） | `cargo check --workspace --all-targets --locked` | 通过（exit 0） |
| Clippy | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过（exit 0，无告警） |
| 测试 | `cargo test --workspace --locked` | **50 passed / 0 failed**（exit 0） |
| 发布构建 | `cargo build --workspace --release --locked` | 通过（exit 0；产出 `target/release/dhx.exe`、`target/release/dhx_godot.dll`） |

### 测试明细（cargo test）

| 包 / 目标 | 通过 | 说明 |
|---|---:|---|
| `dhx-model` 单元测试 | 17 | 几何/isqrt/输入归一化/五行/角色校验/随机/存档 DTO 等 |
| `dhx-content` 集成（`tests/load_data.rs`） | 4 | 真实 data 校验（5/18/4/1/2，12 件装备）、digest 稳定与敏感、重复 ID 拒绝、缺失引用拒绝 |
| `dhx-save` 集成（`tests/store.rs`） | 6 | 往返、三槽独立/非法槽、最新负载损坏回退、清单损坏回退、两代全坏不覆盖、inspect/缺失槽 |
| `dhx-sim` 单元测试 | 6 | `rules.rs` 3（派生属性/伤害公式/五行×亲和）+ `util.rs` 3（圆-格碰撞/滑动/扇形） |
| `dhx-sim` `tests/acceptance.rs` | 1 | `Bot::run_acceptance` 无头闭环（首领击败、领奖、功德≥30、穿戴装备、completed） |
| `dhx-sim` `tests/gameplay.rs` | 7 | 初始状态、接榜需在板前、穿脱改派生属性、快照往返哈希一致、digest 篡改拒绝、同 seed 回放一致、死亡回村扣铜钱 |
| `dhx-cli` 集成（`tests/cli.rs`） | 9 | validate 通过/非法内容退出 2；simulate 报告字段与 `reload_verified=true`、三槽落盘、缺省目录清理；replay 校验通过/篡改退出 1/不带 flag 退出 0；inspect-save 与篡改/缺失/非法槽退出 2 |
| **合计** | **50** | 0 failed，0 ignored |

## 2. CLI 实测输出摘要

```text
$ cargo run -q -p dhx-cli -- validate --data data
内容校验通过: data
  skills: 5 / items: 18 / enemies: 4 / quests: 1 / maps: 2
  digest: a371661c2bf8268e738bf2332693a9eac40f744457afc6ea44526d25274e1e9e

$ cargo run -q -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash
回放完成: seed=2026
  state_hash: 97d038129db1b67439085c8e35a3e29632c1b88c888c5ae968ba34537778191b
  karma: 30 / copper: 484 / ticks: 6356 / completed: true
回放校验通过: state_hash / karma / copper / ticks 全部一致

$ cargo run -q -p dhx-cli -- simulate --seed 2026 --out .staging/sim-report.json --saves-root .staging/sim-saves
模拟完成: seed=2026 ticks=6356 karma=30 copper=484 completed=true
  picked: 23 项, equipped: 6 项, kills: 14 个, deaths: 0
  boss_defeated: true, quest_claimed: true
  slot 1 generations: [1, 2], slot 1 payload_verified: true
  reload_verified: true (saved == reloaded 97d03812…8191b)

$ cargo run -q -p dhx-cli -- inspect-save --root .staging/sim-saves --slot 1
存档槽位 1: player 林青 / map.shidengdu / 大荒历 1年1月1日 09:45 / tick 6356
  generation: 2 / hash: 97d03812…8191b / generations: [1, 2] / payload_verified: true
  slots: 1=gen2, 2=gen1, 3=gen1
```

## 3. Godot 无头测试

| 测试 | 命令 | 结果 |
|---|---|---|
| 桥接冒烟 | `Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd` | **0 failures**（GameSession 实例化、version、setup digest、5 出身、new_game、HP 340、5 技能、初始 2 件物品、地图 30 行、move 命令、step(0.5s) 截断 15 tick + 0.25s 共 30 tick、位置北移、aim 生效、存槽 1、list_slots、重开新会话 setup+load_game、tick/姓名/位置恢复、drain_events） |
| UI 冒烟 | `… --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd` | **0 failures**（27 项：main.tscn 加载、GameSession、主菜单、建角打开/校验/建档案、start_new_game、GameScreen/World/Hud/Panels 存在、view 地图/姓名/ticks>0、六个面板开关、request_save/load_game、tick 一致、toast） |
| 主场景空转 | `… --headless --path godot --quit-after 180` | 无 SCRIPT ERROR / ERROR |

## 4. 窗口实机端到端（真实输入事件 + 截图）

- 命令：`Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd`（窗口 1280×720，OpenGL 3.3 / NVIDIA RTX 3060）。
- 输入方式：通过 `Input.parse_input_event` 注入真实 `InputEventKey`（WASD 按住/释放、Q/E/R/F/G/Z/I/M/K/Esc、F 遁术）、`InputEventMouseMotion`（瞄准）、`InputEventMouseButton`（左键普攻、UI 按钮点击）；坐标经 `root.get_final_transform()` 从画布坐标换算到窗口像素。
- 过程：主菜单点「新游戏」→ 键入姓名 `LinQing`（逐字符 unicode 输入）→ 选出身「修仙世家」→ 选木灵根 → 根骨 ＋5 → 点「踏入大荒」→ WASD 走到悬赏板 → G 开悬赏面板 → 点「接取悬赏」→ Esc → 走到传送点 → G 进黑风林 → 沿 8 个路径点推进并自动战斗（真实按键/鼠标）→ 击败黑风狼王（首次尝试即完成，tick 5240）→ 走回石灯渡 → 悬赏板 G → 点「领取奖赏」→ 结算面板「继续」→ I 行囊点「装备」→ K 存读档点槽位 1「保存」→ Esc 暂停（验证 tick 冻结 30 帧不变）→「返回主菜单」→「读取存档」→ 槽位 1「读取」→ 验证恢复。
- 结果：**48 PASS / 0 FAIL，0 次点击重试，22 张截图**，退出码 0，日志无 SCRIPT ERROR/ERROR（日志副本：`artifacts/e2e_final.log`）。
- 断言覆盖：键入姓名、出身、建角校验、进入游戏、世界/HUD 创建、起始地图/姓名、鼠标瞄准方向、走到悬赏板（`interact.kind=bounty_board`）、G 开面板、接榜后 `active`、Esc 关面板、到传送点、G 切图 `map.heifenglin`、黑风林全流程完成、`completed`、功德 30、回到石灯渡、再次开悬赏面板、领奖后弹出结算面板、`claimed`、领到回气丹、功德累计 30、I 开行囊、点「装备」、装备槽更新、K 开存读档、槽位 1 写入、Esc 开暂停、暂停冻结、返回主菜单、主菜单读档面板打开、槽位 1 读取按钮可用、读档后进入游戏、恢复姓名/铜钱/功德/时间线/任务状态 claimed/地图/已穿戴装备。
- 截图（`artifacts/screenshots/`，1280×720 PNG，共 22 张）：`01_main_menu`、`02_creation`、`03_creation_filled`、`04_village_start`、`05_village_board_prompt`、`06_quest_panel`、`07_quest_accepted`、`08_village_portal`、`09_forest_enter`、`10_boss_defeated`、`11_back_in_village`、`12_village_return`、`13_quest_claimable`、`14_settlement`、`15_inventory`、`16_inventory_equipped`、`17_save_panel`、`18_save_done`、`19_pause_menu`、`20_back_to_menu`、`21_menu_load_panel`、`22_loaded_game`。
- 视觉复核口径：当前会话模型不支持读图，**未做人工目视复核**；对截图做了程序化检查（尺寸 1280×720、非空白像素统计）。UI 的节点/文案/状态由 ui_smoke 与 e2e 断言覆盖。

### 实机 E2E 稳定性记录（如实）

- 开发期共运行 8 次窗口 E2E（含诊断探针 2 次）：先后暴露并修复了 ①悬赏面板每 tick 重建导致点击丢失（修复：构建时写入签名 + 鼠标按下期间不重建）②GDScript 成员名 `ready` 与 Control 信号冲突 ③瞄准依赖 Viewport 缓存鼠标位置（改为跟踪 `InputEventMouseMotion.position`）④测试脚本访问已释放的 `game` ⑤主菜单读档面板断言节点路径写错 ⑥点击坐标未按 `root.get_final_transform()` 从画布换算到窗口像素（`canvas_items` 拉伸下窗口尺寸可能不等于 1280×720）。
- 修复后最后 2 次完整运行均为 **0 FAIL**；最终版本运行：48 PASS / 0 FAIL / 0 次点击重试 / 首领战首次尝试完成（tick 5240）。
- 更早的运行中自动战斗脚本曾在首领战死亡后重试（`attempt 1` 完成）；这是脚本玩家操作水平问题，非模拟缺陷——无头 `bot.rs` 在同 seed 下 0 死亡、6356 tick 完成。

## 5. 未执行 / 未验证

| 项 | 原因 |
|---|---|
| Linux 构建与运行 | 本机仅 Windows；未安装交叉目标 |
| Web/Wasm 试跑 | 未做 gdext Wasm 探针与模板 |
| cargo audit / cargo deny / Miri | 外部工具未安装；业务代码无 unsafe（仅 gdext 入口） |
| 性能基准 / 长时间浸泡 | M11 范围 |
| 人工目视 UI 复核 | 会话模型不支持读图（已用程序化像素统计 + 节点断言替代） |
| 真实物理鼠标/键盘的人工试玩 | 本会话 CUA 授权超时不可用；以引擎内注入真实输入事件替代（同一 `Input` 管线），并非 OS 级输入 |
## 6. M3 修炼与突破测试结果（v0.2.0，2026-12-19 追加；以当次真实输出为准）

| 检查 | 命令 | 结果 |
|---|---|---|
| 格式 | `cargo fmt --all -- --check` | 通过（exit 0） |
| 编译 | `cargo check --workspace --all-targets --locked` | 通过（exit 0） |
| Clippy | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过（exit 0） |
| 测试 | `cargo test --workspace --locked` | **63 passed / 0 failed**（dhx-model 22、dhx-content 4、dhx-save 6、dhx-sim 6 单元 + 1 acceptance + 7 gameplay + 8 cultivation = 22、dhx-cli 9） |
| 发布构建 | `cargo build --workspace --release --locked` | 通过（exit 0） |
| 桥接冒烟 | `--headless --path godot --script res://tests/smoke.gd` | 0 failures（桥接版本 0.2.0） |
| UI 冒烟 | `--headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd` | 0 failures（含「cultivation panel opens」断言） |
| 导出版自检 | `Godot … --headless -- --selftest`（编辑器工程） | `DHX_SELFTEST_OK`，digest `7d7130ca…e2558b9f6` |
| 回放 | `dhx replay --file fixtures/m1.replay.json --verify-hash` | 通过：state_hash `19911e21…858bb6a`、karma 30、copper 484、ticks 6356 |
| 模拟+读档 | `dhx simulate --seed 2026` | `reload_verified=true`（saved == reloaded `19911e21…`），picked 23、equipped 6、kills 14、deaths 0 |
| 窗口实机 E2E | `Godot … --path godot --script res://tests/e2e_play.gd` | **54 PASS / 0 FAIL / 0 次点击重试 / 25 张截图**（首领战 attempt 0 完成，tick 4873；新增修炼面板→闭关 90 日→炼气九层圆满→冲关→筑基前期） |
| Windows 安装包 v0.2.0 | 静默安装到 `.staging/win-install-v2` → 已安装程序自检 → 卸载 | `DHX_SELFTEST_OK`；卸载后目录/快捷方式/注册表清除干净 |
| Linux 安装器 v0.2.0 | WSL `--dir /tmp/dhx-v2 --yes` → 自检 → `uninstall.sh` | 安装后自检 `DHX_SELFTEST_OK`；卸载干净 |
| Linux 导出版 | WSL 内 `dist/linux/DaHuangXing-RS.x86_64 --headless -- --selftest` | `DHX_SELFTEST_OK` |

### v0.2.0 开发期发现并处理的问题

1. **版本号进入 `state_hash`**：升级到 0.2.0 后 `SaveData.game_version` 变化导致回放哈希不匹配；重新生成 `fixtures/m1.replay.json`（ADR-015）。
2. **`CultivationView` 重复 derive / `CastingView` 丢失 derive**：脚本替换时误插入，编译报错后修正。
3. **境界阶梯测试步数**：从凡人到化神圆满实际为 25 步（原断言 24），修正测试断言。
4. **闭关测试断言**：闭关在「修为圆满可冲关」时提前结束，实际推进天数小于请求天数；测试改为断言 `>0 且 ≤10 日`。
5. **修炼面板冲关按钮在 E2E 中短暂禁用**：闭关点击后面板重建期间按钮处于重建间隙；E2E 增加「等待按钮可用再点击」后通过（非产品缺陷，是测试时序）。
6. **`build_release.ps1` 被 Windows PowerShell 5 解析失败**：UTF-8 无 BOM 中文脚本在 PS5 下报语法错误；改为带 BOM 的 UTF-8。另外导出目录缺 `data/` 导致导出版自检失败：构建脚本补充把 `data/*.toml` 复制到 `dist/{windows,linux}/data`。
7. **`dhx save` 内容 digest 校验**：`SaveError::ContentDigestMismatch` 此前定义未用；新增 `SaveStore::load_with_digest` 并由桥接层调用。

### v0.2.0 未验证项

| 项 | 原因 |
|---|---|
| Linux 桌面图形实机（画面/输入） | WSL 无桌面会话，只做无头自检与安装器验证 |
| Windows 安装向导交互界面 | 用静默安装验证同一脚本逻辑 |
| v0.1.0 旧档读取/迁移 | 内容 digest 与 schema 变化，无迁移代码（明确拒绝） |
| 修炼数值平衡 | 初值未经 100k 样本模拟校准（`dhx balance` 属后续） |
| 天劫/心魔、丹药加成、境界战斗加成、`CultivationLog` 持久化 | M9 / 后续迭代 |