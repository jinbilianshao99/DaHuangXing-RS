# 测试计划（TEST_PLAN）

## 战后议盟与定向出使（v0.10.0）· 2026-12-26

- 以同一世界分两路连续过日 360 次。一路不读档，另一路每九天和战后存读档，逐日核对所有宗门数据。要求自然出现改盟、使者和多轮战事。
- 构造跨盟互信、库存悬殊和战力接近的局面。验证停战结束后的唯一议盟机会、好感上限、实拨援药、灵脉守方与玩家长老战力归属。覆盖非法同盟、好感键、目标和议盟标记。
- 分别进入每座山门核对出使门人。旧档无目标时只补一个目的地，次日结束差事后清理。用真实窗口查看「宗门往来」并返回名册。

## 四宗外交 · 2026-12-20

外交验收覆盖旧档中立缺省、关系边界、无效差事、停战与交战互斥、盟内援药守恒、粮草救治、两档关系对停战时长的影响，以及反复读档与连续运行 120 天的逐日对比。面板检查差事与悬停全文、关系数值、停战剩余天数和 720p 高度。


## 0.9.0 自主世界

- 无输入跨过午夜，核对修士抄卷、村账和日结只发生一次。对照实时、批量推进及战时重载。
- 将一名村民设为寿尽前三日，核对离场、账目冻结和读档。长期推进 400 日，核对功法、境界、灵脉归属与战报上限。
- 原地跨过第 2、3、7 日，检查使者离返和拒绝越权拜师。两座山门进出，停招时本门可交药换卷。
- 旧档迁移以正式内容摘要为准，损坏战况拒绝加载。Godot 检查名册、大事记和 720p 布局。
- `crates/dhx-sim/tests/society_regressions.rs` 6项：递补 `adept.bailu` 必须回到百草灵谷而非青玄剑宗；某院无人值守时 `war_days` 仍逐日扣减；战后败方折损境界最低门人，村账 `deceased`、行程缓存与读档一致；晋升需门贡/境界，辞门清零，存档往返保留职级；职级解锁大额捐药与学功减免，玩家境界/职级计入宗门战兵力。


## v0.8.0 回归方法

1. 执行 cargo fmt、check、Clippy、test、release 构建。执行 python scripts/gen_maps.py 重建地图，再运行 scripts/sync_data.ps1。核查地图可达性和新旧内容摘要。
2. 用 dhx replay --file fixtures/m1.replay.json --verify-hash 验证 2026 种子，检查功德 30、铜钱 493、17283 tick 和状态摘要。
3. 运行 Godot smoke.gd 和 ui_smoke.gd。检查新角色不能炼化，休整能跨日，门派与行囊在 720p 不溢出。
4. 使用 e2e_play.gd 实际走到北岸，完成捐药传功与读档。比较同一场景截图。导出后执行两平台 --headless -- --selftest 并回验打包文件摘要。

## 历史记录

> 分层测试策略、现有用例与运行命令；未执行项与原因。观测时点 2026-12-19，源码版本 v0.6.0（§6为工坊增量，前序为基线）。

## 1. 分层与现状

| 层级 | 目标 | 现有用例 / 文件 | 运行命令 | 状态 |
|---|---|---|---|---|
| 单元测试（模型/规则） | 纯逻辑：ID/几何/五行/角色/随机/伤害公式/碰撞/扇形/**剑气几何/五行反应/基点缩放/境界** | `dhx-model` 22 项；`dhx-sim` 库内 11 项（`rules.rs` 7、`util.rs` 4，v0.5.0 新增派生属性与摘要单测） | `cargo test -p dhx-model -p dhx-sim --lib` | 已执行通过 |
| 内容集成 | 真实 `data/*.toml` 校验（v0.5.0：8 技能/25 物品/6 敌人/1 任务/7 地图/4 功法；新增材料、新敌五行/掉落、功法被动摘要与数值）、重复 ID、缺失引用 | `crates/dhx-content/tests/load_data.rs` 4 项 | `cargo test -p dhx-content` | 已执行通过 |
| 存档故障注入 | 往返、三槽独立、非法槽、最新负载损坏回退、清单损坏回退、两代全坏不覆盖、inspect | `crates/dhx-save/tests/store.rs` 6 项 | `cargo test -p dhx-save` | 已执行通过 |
| 玩法集成（M1 回归） | 初始状态（含 8 技能）、接榜需在板前、穿脱改变派生属性、快照往返哈希一致、digest 篡改拒绝、同 seed 回放一致、死亡回村 | `crates/dhx-sim/tests/gameplay.rs` 7 项 | `cargo test -p dhx-sim --test gameplay` | 已执行通过 |
| 战斗扩展（M2） | 庚金剑气贯穿两敌并留金印；木印→火球共鸣增伤+回灵；木印→庚金破招打断非首领前摇；狼王免疫打断仍吃增伤；寒滞使 20 tick 追击位移从约 840 降至约 540；回春祛毒（真实毒藤妖中毒）；回春治疗量 119/满血拒绝且不扣灵力 | `crates/dhx-sim/tests/combat_m2.rs` **7 项** | `cargo test -p dhx-sim --test combat_m2` | 已执行通过 |
| 功法战斗被动（v0.5.0） | 引气诀灵力池+20且研习不补蓝、伪造未学主修无效；长春功气血/木直接伤害/回春治疗；焚天诀攻击/火直接伤害；金刚诀气血/防御/护盾；换修重算不补血蓝、读档保留；火狐受水系伤害与寒滞；残傀受火系伤害并留火印 | `crates/dhx-sim/tests/combat_builds.rs` **7 项** | `cargo test -p dhx-sim --test combat_builds -- --nocapture` | 已执行通过 |
| 修炼集成（M3） | 初始凡人、无功法不能修炼、打坐自动精进、冲关前置、闭关推进/提前结束、冲关成功与耗日/寿元、存档往返、寿元耗尽只触发一次 | `crates/dhx-sim/tests/cultivation.rs` 9 项 | `cargo test -p dhx-sim --test cultivation` | 已执行通过 |
| 世界与互动（M4） | 5 扇门通向室内、家具≥4、进屋/出门、NPC 26 秒后移动、村长赠《引气诀》解锁修炼、一次性话题、3 灵草换《焚天诀》、灵根不合/境界不足拒绝研习 | `crates/dhx-sim/tests/world_m4.rs` 6 项 | `cargo test -p dhx-sim --test world_m4` | 已执行通过 |
| 验收场景（无头） | 用真实命令 API 跑完整闭环（接榜→黑风林→拾取穿戴→首领→30 功德→领奖） | `crates/dhx-sim/tests/acceptance.rs` 1 项（`Bot::run_acceptance`） | `cargo test -p dhx-sim --test acceptance` | 已执行通过 |
| CLI 端到端 | 4 命令退出码与输出、fixture 回放校验、篡改检测、inspect-save | `crates/dhx-cli/tests/cli.rs` 9 项 | `cargo test -p dhx-cli` | 已执行通过（夹具已重生成） |
| 确定性回放 | `fixtures/m1.replay.json` 哈希/karma/copper/ticks 校验 | `fixtures/m1.replay.json` | `cargo run -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash` | 已执行通过 |
| 桥接冒烟（无头 Godot） | 扩展加载、版本 0.5.0、内容 8 技能/6 敌、建局、命令、步进、视图、地图、存读、事件、引气诀被动摘要 | `godot/tests/smoke.gd` | `Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd` | 已执行 0 失败 |
| UI 冒烟（无头 Godot） | 主菜单→建角→游戏→八格技能栏/五行徽记/视口→行囊 24 条压力布局→功法被动摘要标签→道法图鉴八卡/异兽提示→悬赏/修炼/NPC/存档/暂停/结算→存读→toast | `godot/tests/ui_smoke.gd` | `… --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd` | 已执行 0 失败 |
| 主场景空转 | 无头运行主场景 180 帧无脚本错误 | `godot/scenes/main.tscn` | `… --headless --path godot --quit-after 180` | 已执行 |
| 实机端到端（窗口） | 真实渲染 + 输入事件走完整闭环；新增 B 图鉴 720p 适配、T/V/X 实机输入、剑气与真实连携事件日志、截图 | `godot/tests/e2e_play.gd`、`artifacts/screenshots/*.png`、`artifacts/e2e_m2.log` | `Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd` | 已执行，当次结果见 TEST_REPORT |
| 质量门禁 | fmt / check / clippy -D warnings / test / release build / 扩展 / 数据同步 / Godot 冒烟 | `scripts/check.ps1` | 同左 | 见 TEST_REPORT |

## 2. M2 测试设计要点

- **权威判定优先**：`combat_m2.rs` 只通过 `Game::new/submit/advance/view/drain_events` 与公开 `SaveData` 摆放局面，不直接写 ECS 组件。站位由公开快照修改 `player.map/pos` 后 `Game::from_save` 得到合法局面，等价于玩家走入该格。
- **可复现**：固定 seed 2026；事件 `BeamFired/ElementReaction/Heal/Damage` 是断言证据。首领 id 2001、影魅1006、黑风狼1001/1002/1007 来自 `data/maps.toml`。
- **反例/边界**：同元素只刷新；无相生相克组合不触发（规则单测）；满血无异常回春被拒且不扣灵力；首领免疫打断；未减速位移反例（>840）与减速后区间 400–560 对比；剑气遇墙/边界截断单测。
- **界面验证**：`ui_smoke.gd` 断言真实实例化 HUD 有 8 个技能槽、第 5 槽（索引4）为庚金剑气且带金元素、道法图鉴 8 卡、技能栏/图鉴关闭按钮在视口内；窗口 E2E 额外检查 1280×720 内完整显示并截图 `04b_codex`、`09b_gengjin_beam`、`09c_element_reaction`。
- **实机输入边界**：E2E 通过 `Input.parse_input_event` 注入真实输入事件（同一 Input 管线），不是 OS 级物理键鼠；模型不支持读图，未做人工目视审美验收。

## 3. 未执行 / 后续测试

| 项 | 设计 | 原因 |
|---|---|---|
| proptest 属性测试 | 对 `compute_damage/scale_bp/reaction_between/isqrt/move_circle` 做随机不变量 | 未引入 proptest（当前无新增依赖） |
| Criterion 基准 | `Game::step`、`snapshot`、`view`、`SaveStore` | M11；无数据 |
| 10000 NPC / 100 游戏年压测、长时间浸泡 | `bench-world`、>1 小时连续运行 | M5/M11；未执行 |
| 跨平台原生测试 | Linux 桌面图形、Wasm 探针 | 本机 Windows；Web 未做，Linux 仅按发布脚本实际结果记录 |
| 人工视觉/手感评审 | 试玩八式神通、连携可读性、图鉴信息密度 | 当前会话模型无图像输入，仅有布局几何、事件日志与截图文件 |
| cargo audit / deny / Miri | 供应链与未定义行为检查 | 外部工具未安装；业务无 unsafe（仅 gdext 入口） |

## 4. 本轮（M2）发现并修复的问题

1. **基线夹具漂移**：工作树起始时 M4 代码实际哈希 `06632ec9…` 与夹具 `a10af144…` 不符，CLI 2 项失败；M2 完成后按真实 simulate 重生成 `ae04b33e…`，CLI 9 项恢复全绿。
2. **事件字段名冲突**：serde 内部标签 `kind` 与新事件字段 `kind` 冲突导致 `EventKind` 无法派生；字段改名 `reaction`，UI 同步。
3. **GDScript 通道误用**：对 `Color` 分量 float 调 `lightened()` 解析失败；改为对 `Color` 整体提亮再取分量，世界脚本正常加载。
4. **测试站位错误**：首版贯穿测试把影魅放在玩家身后；改为从 (34,30) 向东发射，实测同时命中影魅1006与黑风狼1007。
5. **旧扩展 DLL 未更新**：首次 Godot 冒烟仍加载 v0.3.0 扩展，报 `unknown variant chill` 与版本失败；重新 `cargo build -p dhx-godot --release --locked` 并核对 DLL 修改时间后通过。教训：必须重建/复制扩展再跑引擎测试。
6. **无头视口尺寸**：headless 视口为 1280×1280 而非 720，布局断言改为相对 `root.get_visible_rect().size.y`；真实 720p 适配由窗口 E2E 的关闭按钮 rect 断言确认。
7. **行囊面板随物品增多越出 720p（实机 E2E 首轮发现）**：新增技能使自动战斗拾取 19 件物品后，右侧 `ScrollContainer` 最小高度随内容增到 470px，整面板 926px，`研习《长春功》` 按钮 y=771 超出画面，后段 3 项失败。修复：左右两列均放入固定最小高度的普通 `Control` 视窗（左装备槽 250px、右物品区 190px 起），内部 `ScrollContainer` 锚定填满并独立滚动；空装备槽改单行。`ui_smoke.gd` 暂停主循环刷新后用 24 条物品做真实压力布局：面板高 674px、列表高 2562px、视窗 218px，全部通过。E2E 点击滚动区按钮前用 `ensure_control_visible` 滚入视野。
8. **实机 E2E 将概率冲关硬编码为必成功**：M2 改变战斗耗时后同一测试的冲关尝试 tick 变化，73.4% 冲关实际失败，旧断言因标签未变误报产品缺陷；且 `_click_button_until` 只等标签变化会在失败时重试。修复：等待条件接受标签变化或修为/寿元下降；断言成功→`foundation`，失败→仍炼气且修为/寿元/气血均实际下降；Rust 集成测试仍独立验证确定性的成功路径。首领战重试与掉落收集同样按实际世界状态处理，不假定脚本永不死亡或所有掉落可达。

## 5. v0.5.0 测试增量

### 新增用例与断言

- **`combat_builds.rs`（7 项，公开 API）**：`yinqi_passive_raises_mana_pool_and_tampered_active_is_ignored`、`changchun_passive_boosts_hp_healing_and_wood_damage`、`fentian_passive_boosts_attack_and_fire_damage`、`jingang_passive_boosts_hp_defense_and_earth_shield`、`switching_techniques_recomputes_stats_without_free_heal_or_mana_refill`、`ember_fox_can_be_hit_by_water_and_chilled`、`iron_golem_is_burned_by_fireball_and_takes_fire_mark`。通过与同局面不同主修的伤害/治疗/护盾对比验证增量归属，不依赖 E2E 战斗耗时。
- **Rust 单测**：`rules.rs` 增 `technique_passives_extend_derived_stats`、`technique_combat_summary_is_readable`；内容加载断言 25 物品/6 敌/五行覆盖/黑风林17敌/新敌数据/四门功法被动值；`gameplay.rs` 初始视图功法列表长度4；`world_m4`、`cultivation`、`combat_m2` 等全部旧测继续通过。
- **Godot 无头**：`smoke.gd` 版本改期望 `0.5.0`、setup report `enemies==6`、引气诀 `combat_summary=="灵力上限+20"`；`ui_smoke.gd` 查真实功法卡片节点 `TechniquePassive_tech_changchun` 含 `回春治疗+30%` 与 `木系直接伤害+10%`，并复测24条行囊压力与道法图鉴。
- **窗口 E2E**：学习引气诀后断言真实视图 `max_mp==176`；取得《长春功》切换主修后断言 `max_hp` 恰增加40并保留在后续存读流程；原有八格/B图鉴/T/V/X/连携/冲关/首领/存档路径全部重跑。新异兽不在此主线脚本路线上，不把该 E2E 当作新造型或新敌完整战斗体验的验证。

### 测试工具问题与修正（非产品规则变更）

- 首轮 v0.5.0 窗口运行在进入黑风林后，机器人长时间停在同一点，`hp=229/mp=2/pos` 连续四次心跳（每900帧）不变，直到耗尽单次4000帧战斗预算；旧脚本未打印 `tick`/目标，不能仅凭该日志确定它具体追向哪只敌人。测试机器人没有寻路、只按最近敌人方向按键是既有局限；当时未改动产品输入/AI规则。
- 复跑前给 `_fight_until_clear` 加诊断与有界进展判定：每帧记录玩家锚点、存活敌人总血量与当前灵力；180 帧内三者都无变化则视为本次交战无进展（疑似被地形挡住/目标不可达），释放按键返回 `false`，`_walk_waypoints` 结束本次纠缠并继续赶路。超时/卡住时打印 `tick`、最近敌人 `def_id`、距离、施法状态、面板与暂停状态，便于区分产品冻结与机器人走位问题。保留4000帧战斗预算，首领流程仍以真实悬赏完成状态验收。该修改只作用于测试脚本。

## 6. v0.6.0 工坊测试增量

- **权威集成 `crates/dhx-sim/tests/production.rs` 8项**：精确工期托管、赤羽回元丹链与RestoreBoth、傀心玄甲与赤羽法衣装备增量、取消返还与完工清任务、工位/材料/铜钱/单任务拒绝、满包暂存与领取、任务读档与旧JSON缺省。全部只走公开Game API/Command/SaveData；工位站位由公开存档DTO摆放后from_save重建。
- **内容**：真实数据 items28/recipes5/装备模板14/两工位/三新物品；内存源列表增 recipes.toml，digest 稳定/敏感测试继续通过。
- **Godot**：smoke 27项（版本0.6.0、report recipes5/items28、初始production5配方无任务）；ui_smoke 48项（真实面板节点、配方行、离站按钮禁用、模拟完工领取按钮启用、面板高471px）。UI冒烟的完工态是注入的显示DTO，只验证界面绑定，不代替Rust规则测试。
- **窗口E2E**：继续复用既有主线77项，未增加工坊路线；因此不能证明工坊的真实窗口输入全流程。若后续补专项，应真实走到药铺丹炉按G、点开工、离站/回站、等待/取消/满包领取，并从`production_log`与权威视图验证。
- **未执行**：每条非法配方的独立负例单测、经济大样本、工坊专项窗口E2E、人工目视/手感。

## 7. v0.7.0 熟练度测试增量

- **纯规则** `rules::tests::mastery_ranks_progress_scaling_and_cost_discount_are_deterministic`：门槛边界、进度基点、封顶840、全字段110%/150%舍入、耗蓝下限0。
- **公开API集成** `crates/dhx-sim/tests/mastery.rs` 5项：初始入门；打坐+匹配施法升档并实际按减免扣蓝；大成缩放派生/治疗/仅同系减免；不匹配/未主修不增长；化境封顶、继续打坐不重复事件、切修各自保留、读档、未知ID过滤、旧JSON缺字段空表。所有权威测试只经 Game 公共接口与 SaveData/Command，不直接改 ECS。
- **Godot**：smoke28（版本0.7.0、初始熟练字段）；ui_smoke50（合成已学视图显示熟练度行/被动倍率/减免，真实布局已学一行h682、压力h666、滚动178）。
- **窗口E2E**：复用旧主线77项，不含长时打坐升档专项；真实升档由Rust测试覆盖，界面绑定由无头节点覆盖，二者都不等于人工试玩。
- **未执行**：成长节奏大样本平衡、真实窗口长时打坐截图、人工目视/手感、训练NPC/丹药加速等尚未实现功能。
