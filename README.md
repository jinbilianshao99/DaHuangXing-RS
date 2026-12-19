# 凡人问仙录·大荒行（DaHuangXing-RS）

> 2D 俯视角实时动作 RPG + 沙盒修仙模拟（单机离线）。当前版本 **0.2.0**，里程碑 **M3：修炼与突破**（在 M1 首个可玩垂直切片之上迭代）。
> 设计总纲见 `DaHuangXing-RS-Design-v2.0.md`；实现事实见 `docs/`。

## 软件简介

玩家在原创东方玄幻世界「大荒」中从凡人起步。M1 交付设计稿 §0.1 定义的首个可玩闭环：

**创建人物 → 石灯渡悬赏板接榜 → 过桥进入黑风林 → 实时战斗、拾取并穿戴装备 → 击败首领「黑风狼王」获 30 功德 → 返回悬赏板领奖 → 三槽存档 → 关闭重开后读档恢复。**

权威游戏逻辑全部在 Rust（`dhx-sim`，60Hz 固定 tick、确定性随机、bevy_ecs 独立使用）；Godot 4.7.2 只做输入采样、渲染与 UI。

## 核心功能（M1 实际范围）

- **建角**：姓名（1–16 字）、5 种出身（农家/孤儿/商贾/武者/修仙世家，各带初始物品与属性修正）、年龄 16–30、灵根（单/双/天灵根，五行亲和）、五项属性（根骨/悟性/气运/神识/气质，基础 50 + 10 点可分配）、随机开局。
- **即时战斗**：WASD 移动、鼠标瞄准、左键普攻（扇形）、右键格挡（减伤 50%，移速 60%）、Q 青元剑气（木·直线弹道）、E 赤炎火球（火·范围+灼烧）、R 灵盾术（护盾）、F/Space 遁术（位移）。前摇/后摇/冷却/灵力消耗、五行克制（1.25/0.8）、灵根亲和（+10%/+15%）、暴击（气运）。
- **敌人**：黑风狼（近战）、毒藤妖（远程·中毒）、影魅（潜行突袭）、黑风狼王（首领：半血狂暴、震地预警圈、蓄力冲锋预警线、召唤狼群）。
- **掉落与装备**：12 件装备模板（主武器/衣甲/头部/鞋履/饰品两槽）、2 种消耗品、4 种材料；30 格背包；穿脱实时更新派生属性；满包不销毁物品。
- **悬赏与因果**：接榜（需在悬赏板前）→ 击败目标 → 领奖（幂等，需在板前）；功德账本与事件；死亡损失 10% 铜钱并回村半血复活。
- **地图**：石灯渡 40×30（村落、石桥、传送点、悬赏板、6 位 NPC）、黑风林 56×44（14 个敌人含首领）；圆-格碰撞、子步进防穿透、沿墙滑动。
- **修炼与突破（M3）**：打坐（Z）或修炼面板（C）每秒按环境倍率获得修为；闭关（1/7/30/90 日）批量推进世界时间并按日结算修为（修为圆满可冲关、寿元耗尽或身死时提前结束）；境界 凡人→炼气一至九层→筑基/结丹/元婴/化神（前·中·后·圆满），小境界自动精进，大境界在修炼面板「冲关！」（成功率=基础+灵根+悟性+气运+场地，失败损失修为/寿元/气血并计入历史，耗时 14 日）；寿元按境界基础值+增减账本计算，闭关/冲关推进年龄，寿元将尽提示、寿尽坐化；修炼环境：石灯渡·老槐树下（静室 ×1.5）、黑风林·古灵脉（×2.5）。
- **存档**：三槽；`manifest + generations + blake3 校验`；保留最近两代；最新代损坏自动回退上一代；拒绝覆盖损坏档。
- **CLI**：`dhx validate / simulate / replay / inspect-save`。
- **UI**：主菜单、建角、世界+HUD、行囊/装备、悬赏、NPC 对话、存读档、暂停、结算；宣纸墨色+玉/古铜主题；危险预警用形状+文字+颜色。

## 系统要求

- **运行游戏**：Windows x86_64，支持 OpenGL 3.3（本机验证：NVIDIA RTX 3060，Godot 4.7.2-stable 便携版）。
- **构建 Rust**：Rust stable **1.100.1**（`rust-toolchain.toml` 固定，含 rustfmt/clippy），Edition 2024。首次构建需联网拉取 crates。
- **Godot**：**4.7.2-stable** Windows x86_64 便携版放在 `tools/godot/`（已加入 `.gitignore`，不入库）。GDExtension 以 API 4.7 编译，运行时须 ≥ 4.7。
- **未验证平台**：Linux x86_64、Web（Wasm）、macOS、移动端。

## 目录结构

```
DaHuangXing-RS/
├── AGENTS.md / REQUIREMENTS.md / DaHuangXing-RS-Design-v2.0.md
├── Cargo.toml / Cargo.lock / rust-toolchain.toml / README.md / CHANGELOG.md
├── crates/
│   ├── dhx-model/    强类型 ID、定点几何、五行、角色档案、命令/事件/视图/存档 DTO、DetRng
│   ├── dhx-content/  5 个 TOML 加载、交叉校验、地图可达性 BFS、blake3 digest
│   ├── dhx-sim/      权威模拟：Game 门面、11 个固定顺序系统、规则、刷怪/切图、视图、bot
│   ├── dhx-save/     三槽原子存档（manifest/generations/校验/回退）
│   ├── dhx-godot/    cdylib GDExtension 桥（GameSession，JSON 接口）
│   └── dhx-cli/      bin dhx：validate / simulate / replay / inspect-save
├── data/             内容定义：skills/items/enemies/quests/maps.toml（权威来源）
├── fixtures/         m1.replay.json（回放夹具）
├── godot/            Godot 工程：project.godot、scenes/main.tscn、scripts/*.gd、extensions/、data/、tests/、assets/
├── docs/             ARCHITECTURE / DESIGN / ROADMAP / ACCEPTANCE / DECISIONS / TEST_PLAN / TEST_REPORT / PROGRESS / HANDOFF / BRIDGE / ASSETS
├── scripts/          gen_maps.py、sync_data.ps1、build_extension.ps1、check.ps1、run_godot.ps1
├── artifacts/        screenshots/（实机 E2E 截图，不入库）
└── tools/            godot/（便携版，不入库）
```

## 构建方法

```powershell
# 1) Rust 工作区（debug 检查 / 测试 / release）
cargo check --workspace --all-targets --locked
cargo test --workspace --locked
cargo build --workspace --release --locked

# 2) 把内容定义同步进 Godot 工程（data/*.toml → godot/data/）
.\scripts\sync_data.ps1

# 3) 构建 GDExtension 并复制到 godot/extensions/bin/
.\scripts\build_extension.ps1            # debug
.\scripts\build_extension.ps1 -Release   # release（推荐）

# 4) 一键质量门禁（fmt + check + clippy -D warnings + test + release + 同步 + Godot 冒烟）
.\scripts\check.ps1
```

> 首次在无 `.godot` 缓存的干净检出上运行 Godot 前，先导入一次资源：
> `tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --import`
> （导入会把 `res://extensions/dhx.gdextension` 写入 `.godot/extension_list.cfg`，否则 `GameSession` 类不会被注册。）

## 下载与安装（v0.1.0 发行包）

GitHub Release 页面 <https://github.com/jinbilianshao99/DaHuangXing-RS/releases/tag/v0.2.0> 提供（上一版 `v0.1.0` 仍保留）：

| 平台 | 文件 | 说明 |
|---|---|---|
| Windows x86_64 | `DaHuangXing-RS-v0.2.0-windows-x86_64-setup.exe` | NSIS 安装向导，**可选择安装目录**（默认 `%LOCALAPPDATA%\Programs\DaHuangXing-RS`），创建快捷方式与卸载程序，无需管理员权限 |
| Linux x86_64 | `DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh` | 自解压安装器：交互式询问目录或 `--dir <目录> --yes`（默认 `~/.local/share/DaHuangXing-RS`），创建桌面项与 `~/.local/bin/dahuangxing-rs` |
| Linux 免安装 | `DaHuangXing-RS-v0.2.0-linux-x86_64.tar.gz` | 解压后运行 `DaHuangXing-RS/DaHuangXing-RS.x86_64` |
| 校验 | `SHA256SUMS.txt` | SHA-256 校验值 |

Web（Wasm）与 macOS 包本版不提供。安装细节、构建步骤与验证记录见 `docs/RELEASE.md`。

## 快速开始

```powershell
.\scripts\run_godot.ps1
```

或用便携版直接运行：`tools\godot\Godot_v4.7.2-stable_win64.exe --path godot`。

进入游戏后：
1. 主菜单点「新游戏」→ 填写姓名、选出身与灵根、分配属性 → 「踏入大荒」。
2. 在石灯渡向上走到村中**悬赏板**，按 **G** 打开悬赏面板 → 点「接取悬赏」→ Esc 关闭。
3. 向右走过石桥到 **传送点**，按 **G** 进入黑风林。
4. 沿林间小路向东推进：左键普攻、Q/E 远程技能、R 开盾、右键格挡、F 或 Space 遁术闪避；首领半血后会震地（红圈）与冲锋（预警线），注意走位。
5. 拾取掉落的装备：按 **I** 打开行囊 → 点「装备」；消耗品点「使用」（或在安全处按 Z 打坐回血回灵）。
6. 击败黑风狼王获得 30 功德、任务完成 → 原路返回石灯渡悬赏板按 G → 点「领取奖赏」。
7. 按 **K** 打开存读档面板 → 槽位 1「保存」；Esc 暂停 →「返回主菜单」→「读取存档」→ 槽位 1「读取」即可恢复。
8. 按 **C** 打开修炼面板：点「闭关 90 日」积攒修为（小境界自动精进），炼气九层圆满后点「冲关！」突破筑基。

## 操作键位

| 按键 | 功能 |
|---|---|
| W A S D | 移动（按住） |
| 鼠标 | 瞄准（决定普攻扇形与弹道方向） |
| 鼠标左键 | 普攻（`skill.attack.basic`） |
| 鼠标右键（按住） | 格挡（减伤 50%，移速 60%，格挡中不能施法） |
| Q | 青元剑气（木·直线弹道，12 灵力） |
| E | 赤炎火球（火·范围爆炸+灼烧，18 灵力） |
| R | 灵盾术（护盾 40+神识×0.5，15 灵力） |
| F / Space | 遁术（朝瞄准方向位移 30 格，10 灵力） |
| G | 交互（悬赏板 / NPC 对话 / 传送点） |
| Z | 打坐开关（每秒回 2% 气血、5% 灵力；移动/施法/格挡取消） |
| I | 行囊与装备面板 |
| M | 悬赏面板 |
| K | 存读档面板 |
| C | 修炼面板（打坐 / 闭关 / 冲关） |
| Esc | 关闭面板 / 暂停菜单（暂停冻结模拟） |

面板打开时世界继续运行但角色输入被屏蔽；暂停菜单冻结模拟。按键在 `godot/scripts/main.gd` 运行时注册为 `dhx_move_*`、`dhx_attack`、`dhx_defend` 动作，其余在 `game.gd` 的 `_unhandled_input` 处理（键位重绑界面未实现）。

## CLI 使用示例

```powershell
cargo run -p dhx-cli -- validate --data data
cargo run -p dhx-cli -- simulate --seed 2026 --out artifacts/sim-report.json --saves-root artifacts/sim-saves
cargo run -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash
cargo run -p dhx-cli -- inspect-save --root artifacts/sim-saves --slot 1
```

- 退出码：0 通过；2 参数/配置/内容/存档错误；1 运行或验证失败。
- `simulate` 用脚本玩家（真实命令 API）跑完整闭环，把最终快照存入槽 1 两次（两代）与槽 2/3，再从槽 1 读档重建并严格比较 `state_hash`（`reload_verified`）。缺省临时存档目录在结束后清理，传 `--saves-root` 可保留供 `inspect-save`。
- `fixtures/m1.replay.json` 是**回放夹具**格式（seed/profile/expected_*）；不要用 `simulate --out` 直接覆盖它。

## 配置说明

- **内容定义** `data/*.toml`（权威来源；`godot/data/` 是副本，改完需 `sync_data.ps1`）：`skills.toml`（5）、`items.toml`（19，含下品灵石）、`enemies.toml`（4）、`quests.toml`（1）、`maps.toml`（2，由 `scripts/gen_maps.py` 生成并自检可达性）、`cultivation.toml`（修炼/突破阈值、成功率、寿元、静室与灵脉）。每个文件 `schema_version = 1`，未知字段会被拒绝；改动会改变 `content_digest`，旧存档读档会被拒绝（当前无迁移）。
- **地图**：`maps.toml` 的 `tiles` 为字符网格，`legend` 映射到 `grass/dark_grass/path/water/tree/rock/wall/floor/bridge`；`water/tree/rock/wall` 阻挡。修改地图请改 `scripts/gen_maps.py` 后重跑，避免手写错位。
- **存档**：Godot 侧 `user://saves/slots/slot_<1..3>/{manifest.json, manifest.prev.json, generations/<gen>/world.json}`（Windows 位于 `%APPDATA%\Godot\app_userdata\凡人问仙录·大荒行\saves`）。CLI 用 `--root` 指定。
- **桥接协议**：`docs/BRIDGE.md`（方法、命令、视图、事件字段）。

## 测试与验证

```powershell
cargo test --workspace --locked
tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd
tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd
tools\godot\Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd   # 窗口+真实输入+截图到 artifacts/screenshots/
```

详细用例、结果与未执行项见 `docs/TEST_PLAN.md`、`docs/TEST_REPORT.md`、`docs/ACCEPTANCE.md`。

## 常见问题

- **启动报「启动失败 / 无法加载内容数据」**：`godot/data/` 缺少 TOML 或内容校验失败；运行 `scripts/sync_data.ps1`，并用 `dhx validate --data data` 查看具体错误。
- **`GameSession` 类未找到 / 扩展未加载**：先执行一次 `--headless --path godot --import`；确认 `godot/extensions/bin/dhx_godot.dll` 存在（`scripts/build_extension.ps1 -Release` 会复制），且 Godot ≥ 4.7。
- **读档被拒绝「content_digest 不匹配」**：内容定义改过而存档是旧内容写的；当前无迁移，请开新档（或恢复 `data/` 到旧版本）。
- **窗口内鼠标不移动视角/瞄准不动**：瞄准来自鼠标移动事件；确保窗口有输入焦点（点击窗口内任意处）。
- **帧率低或画面卡顿**：本机为 gl_compatibility 渲染；若显卡驱动不支持 OpenGL 3.3 会回退失败，请更新驱动或换支持 Vulkan 的机器（未验证）。

## 已知限制（如实声明）

1. **M1 范围**：不含修炼/突破/寿元、宗门、NPC 自主生态、交易/生产/洞府、天劫/飞升、动态剧情、音效音乐、设置界面（键位重绑/音量/全屏）。见 `docs/DESIGN.md` §2–3。
2. **平台**：仅 Windows x86_64 实机验证；Linux 构建、Web（Wasm）试玩未验证（设计稿 §11.1 的 Web 探针未做）。
3. **素材许可（重要）**：`godot/assets/third_party/pixel-srpg-forge/dungeon/` 为 Pixel_Poem《2D Pixel Dungeon Asset Pack》，**禁止再分发/转售**，仅可作本地原型占位；已写入 `.gitignore` 不入库，**公开仓库或发行前必须移除或替换**。`monster/` 为 Pixel Frog《Pixel Adventure》（CC0 1.0，已入库）。详见 `docs/ASSETS.md` 与 ADR-012。当前 UI 以程序化绘制为主，像素贴图仅作原型；代码不依赖 `dungeon/`。
4. **旧版迁移**：未取得旧 Godot 项目源码与存档，设计稿 §0.2 的 R0–R3 未执行。
5. **存档迁移**：当前 `save_schema = 2`（新增 `cultivation`、`spirit_stones` 字段），但无旧档升级路径；内容 digest 变化会使旧档不可读（显式拒绝而非静默错读）。v0.1.0 旧档请开新档。
6. **性能**：未做基准/压测；M1 世界规模小（2 地图、14 敌人）。
7. **验证口径**：`cargo build --release` 通过不等于 Linux 可用；`dhx simulate` 的脚本玩家与实机 E2E 是两条独立路径，均在本机 Windows 上实测。