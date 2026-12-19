# 变更记录（CHANGELOG）

格式参考 Keep a Changelog；版本遵循语义化版本。

## [0.1.0] — M1 首个可玩垂直切片（开发中，2026-12-19）

> 状态说明：代码、测试与实机验证均在本机完成；版本尚未发布/打 tag，未推送远程。

### 发行产物（GitHub Release v0.1.0）

- Windows x86_64：`DaHuangXing-RS-v0.1.0-windows-x86_64-setup.exe`（NSIS 安装向导，可指定安装目录，快捷方式/卸载/注册表项）。
- Linux x86_64：`DaHuangXing-RS-v0.1.0-linux-x86_64-installer.sh`（自解压安装器，可 `--dir` 指定目录，桌面项/软链接/卸载脚本）、`DaHuangXing-RS-v0.1.0-linux-x86_64.tar.gz`（免安装）。
- `SHA256SUMS.txt`。
- 导出版新增 `--headless -- --selftest` 自检；`main.gd` 在导出版从可执行文件同级 `data/` 读取内容定义。
- 不提供 Web（gdext 0.5.6 不支持 Wasm）与 macOS 包。

### 新增

- **工程**：Cargo workspace（resolver 3，Edition 2024，`rust-toolchain.toml` 固定 1.100.1）、`.gitignore`、`REQUIREMENTS.md`、`scripts/`（`gen_maps.py`、`sync_data.ps1`、`build_extension.ps1`、`check.ps1`、`run_godot.ps1`）。
- **dhx-model**：强类型 ID（`EntityId`/`ItemInstanceId`/`CommandId`/`EventId`）、定点几何 `Pos/Vec2`（`TILE_UNITS=1000`，`isqrt`、`from_input`）、`Element`（相生相克/倍率）、`Realm`、角色档案（`CharacterProfile`/`Origin`/`SpiritualRoot`/`Attributes`）、`DetRng`（blake3 派生 + SplitMix64）、`Command`/`CommandEnvelope`、`DomainEvent`/`EventKind`、`SaveData`/`Calendar`、`ViewSnapshot`/`MapView`/`CreationOptions`。
- **dhx-content**：5 个 TOML 内容文件（`skills/items/enemies/quests/maps`）加载、schema_version 校验、未知字段拒绝、ID 唯一/命名空间、数值范围、跨引用、地图图例/行宽/出生点/实体可达性 BFS、传送目标合法、blake3 `content_digest`。
- **内容数据**：5 技能（普攻/青元剑气/赤炎火球/灵盾术/遁术）、18 物品（12 装备 + 2 消耗品 + 4 材料）、4 敌人（黑风狼/毒藤妖/影魅/黑风狼王）、1 悬赏（黑风林除妖）、2 地图（石灯渡 40×30、黑风林 56×44）。
- **dhx-sim**：`Game` 门面（`new`/`from_save`/`submit`/`step`/`advance`/`advance_realtime`/`view`/`map_view`/`drain_events`/`snapshot`/`state_hash`）；bevy_ecs 0.20 独立使用；11 个串行固定顺序系统（命令、移动、施法结算、敌人 AI、弹道、状态、死亡/掉落/功德/任务、拾取、打坐、时钟、修订号）；纯规则 `compute_damage`、`derived_stats`、`equipment_bonuses`；圆-格碰撞与子步进滑动；扇形近战；`bot.rs` 无头验收脚本玩家。
- **dhx-save**：三槽 `SaveStore`（`save/load/list/inspect`），`manifest.json` + `manifest.prev.json` + `generations/<gen>/world.json`，blake3 校验，保留 2 代，最新损坏自动回退，全坏不覆盖。
- **dhx-godot**：`cdylib` GDExtension（`godot 0.5.6`，`api-4-7`），注册 `GameSession`（RefCounted，JSON 字符串接口）：`version/setup/creation_options/new_game/load_game/enqueue_command/step/get_view/get_map/drain_events/request_save/list_slots/inspect_slot/is_loaded/state_hash/shutdown`。
- **dhx-cli**（bin `dhx`）：`validate`、`simulate`、`replay --verify-hash`、`inspect-save`；退出码 0/1/2 约定；`fixtures/m1.replay.json`。
- **Godot 工程**：`project.godot`（1280×720、canvas_items 拉伸、gl_compatibility、`run/main_scene=res://scenes/main.tscn`）、`scenes/main.tscn`、`extensions/dhx.gdextension`、`data/`（内容副本）。
- **Godot UI 脚本**（程序化构建，无大量绝对坐标）：`theme.gd`（宣纸墨色玉铜主题与变体）、`backdrop.gd`（水墨山峦背景）、`creation.gd`（建角：姓名/出身/年龄/灵根/属性分配/随机开局/校验）、`skill_slot.gd`、`hud.gd`（状态、日历、任务追踪、首领血条、技能栏、交互提示、toast、受击红晕）、`world_view.gd`（地形/实体/玩家/弹道/掉落/预警/飘字/准星自绘，贴图缺失回退形状）、`panels.gd`（行囊装备/悬赏/对话/存读档/暂停/结算）、`game.gd`（输入采集→命令、事件→表现、面板联动）、`main.gd`（启动、主菜单、屏幕切换、输入动作注册）。
- **测试**：`dhx-model` 17 单元、`dhx-sim` 6 单元、`dhx-content` 4 集成、`dhx-save` 6 故障注入、`dhx-sim/tests/gameplay.rs` 7、`acceptance.rs` 1、`dhx-cli/tests/cli.rs` 9；`godot/tests/smoke.gd`、`ui_smoke.gd`、`e2e_play.gd`（窗口+真实输入+截图）。
- **文档**：`README.md`、`docs/{ARCHITECTURE,DESIGN,ROADMAP,ACCEPTANCE,DECISIONS,TEST_PLAN,TEST_REPORT,PROGRESS,HANDOFF,BRIDGE,ASSETS}.md`。
- **素材**：`godot/assets/third_party/pixel-srpg-forge/`（`monster/` Pixel Adventure CC0 1.0；`dungeon/` Pixel_Poem 自定义许可，仅本地原型占位，禁止再分发），`LICENSE.upstream`、`README.md`、`docs/ASSETS.md`。

### 修复（开发期内发现并修复）

- `compute_damage` 分母缺少一个 10000 导致伤害放大 10000 倍。
- 读档后 `next_entity_id` 漂移（静态 NPC/交互物改用保留 ID 段），`state_hash` 往返一致。
- 悬赏面板每 tick 重建导致按钮点击失效。
- GDScript 成员 `ready` 与 Control 信号冲突。
- 瞄准改为跟踪 `InputEventMouseMotion.position`，不再依赖 Viewport 缓存鼠标位置。

### 已知限制 / 未做

- Linux 构建与运行、Web（Wasm）、macOS/移动端未验证；手柄/键位重绑/音量/全屏设置未实现。
- 修炼突破、宗门、NPC 自主生态、经济生产、天劫飞升、动态剧情、音频未实现（M2–M12）。
- `dungeon/` 素材不可再分发；公开前须替换。
- 存档仅 schema 1，无迁移；内容 digest 变更后旧档被拒绝。
- 无性能基准与压测数据；无 `balance`/`bench-world` 命令。
