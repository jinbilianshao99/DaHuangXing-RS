# 验收矩阵（ACCEPTANCE）

## v0.8.0 验收范围

- 普通调息、药材不足、功法超限与跨日休整分别验证。闭关与炼丹在洗髓台按二倍环境结算。对应 Rust cultivation 测试。
- 拜师需要实际接近。加入后贡献和物资分别记账，退门保留所学。实战击杀后检查一次掉落、业障和重载。散修在炼气和结丹阶段测试两类拓印。
- village 测试覆盖离图结账、资源预订、请客与旧卷加载。Godot 窗口流程增加请客、谷内采集、冲关、访碑、拜师和存读档。完整结果见 [测试报告](TEST_REPORT.md)。

## 历史记录

> 对照设计稿 §0.1「首个可玩验收」逐项列出验收方法、证据位置与当前结论。
> 结论观测时点：2026-12-19，M1（v0.1.0）、M3（v0.2.0）、M4世界与修仙生态（v0.3.0）、M2 战斗扩展（v0.4.0）及 **v0.5.0 功法战斗被动与五行异兽（当前）** 开发完成时。§1–3 为既有闭环与 v0.4.0 历史验收记录，§3.1 为当前增量；当次 v0.5.0 证据以 [TEST_REPORT.md](TEST_REPORT.md) 为准。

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


## 6. M4 世界与修仙生态验收（v0.3.0，2026-12-19 追加）

| # | 验收项 | 验收方法 | 证据 | 结论 |
|---:|---|---|---|---|
| 1 | 未修习功法不能修炼 | 新角色打坐 30 秒修为仍为 0；闭关返回 `no_technique` | `crates/dhx-sim/tests/cultivation.rs::cannot_cultivate_without_technique` | **通过** |
| 2 | 向村长请教获得秘籍并研习后开始产修为 | 走到村长身边 Talk → 得《引气诀》→ LearnTechnique → has_technique=true、主修=引气诀、打坐 10 秒修为 > 0 | `world_m4.rs::talk_to_village_head_grants_manual_and_learning_unlocks_cultivation` | **通过** |
| 3 | 功法上限限制冲关 | 引气诀修满炼气九层后 `can_breakthrough=false` 且 block 含「引气诀」；换修《长春功》后可冲关 | `cultivation.rs::retreat_stops_when_breakthrough_ready` | **通过** |
| 4 | 灵根不合拒绝研习 | 木灵根角色在炼气境研习需火灵根的《焚天诀》→ `wrong_element` | `world_m4.rs::weak_technique_caps_breakthrough_and_wrong_element_is_rejected` | **通过** |
| 5 | 房屋可进入、可出门 | 5 扇门各指向室内地图；从村长家出口按 G 回到石灯渡门口 | `world_m4.rs::village_doors_lead_into_enterable_houses`、`entering_house_and_exiting_back_to_village` | **通过** |
| 6 | 室内有家具装饰 | 每间室内至少 4 件家具（床/桌/椅/柜/书架/灶/桶/箱/罐）且可碰撞 | 同上（content 测试断言 7 张地图、室内含 Bed/Bookshelf） | **通过** |
| 7 | NPC 自主行动 | 村长 26 秒后离开原位并带活动文本 | `world_m4.rs::npc_routine_moves_over_time` | **通过** |
| 8 | NPC 话题交换与一次性标记 | 无灵草时 `missing_item`；有 3 株后扣灵草得《焚天诀》；重复话题 `topic_done` | `world_m4.rs::npc_topic_exchange_requires_items_and_gives_manual`、`talk_to_...` | **通过** |
| 9 | 实机：NPC 对话 → 研习 → 主修切换 → 冲关 | 窗口 E2E：找村长按 G 对话 → 点话题得秘籍 → 行囊研习 → 狼王掉《长春功》→ 研习并设为主修 → 修炼面板冲关至筑基前期 | `godot/tests/e2e_play.gd`（结果见 `docs/TEST_REPORT.md`） | **通过** |
| 10 | 安装包携带 M4 内容 | v0.3.0 安装包安装到自定义目录 → 自检 `DHX_SELFTEST_OK` → 卸载干净 | `docs/RELEASE.md` §5 | **通过** |

**M4 未做 / 未验证**：外部 CC0 素材导入（仅核实候选）；NPC 绕障寻路；功法技能/心法被动/修炼丹药；宗门/坊市/天劫；Linux 桌面图形实机。

## 7. M2 战斗扩展验收（v0.4.0，2026-12-19 本轮）

| # | 验收项（设计稿 §3.2 / §0.1） | 验收方法 | 证据 | 结论 |
|---:|---|---|---|---|
| 1 | 扩展技能组件 | 类型/校验/结算支持 Beam、Heal；原有 Melee/Projectile/Shield/Dash 保留 | `dhx-content/tests/load_data.rs`；`dhx-sim/src/{util,rules,systems}.rs`；`cargo test` 80 passed | **通过** |
| 2 | 八式神通覆盖五行 | 数据 skills=8，元素集合 {金木水火土}；UI 八格与道法图鉴八卡 | `load_data` 断言；`smoke.gd` 8技能；`ui_smoke.gd` 八槽/八卡；窗口 E2E B 图鉴 | **通过** |
| 3 | 直线剑气贯穿且不穿墙 | 从(34,30)向东 T 同时命中影魅1006与狼1007并各留金印；单测墙/边界截断 | `combat_m2::gengjin_beam_pierces_multiple_enemies_and_marks_them`；`util::tests` | **通过** |
| 4 | 相生·共鸣增伤回灵 | 木印→火球：伤害×1.20、回灵5、消耗旧印；灵力账一致 | `combat_m2::wood_then_fire_triggers_resonance_bonus_and_mana_refund`；窗口实机 `resonance:water>wood` | **通过** |
| 5 | 相克·破招打断非首领 | 木印→庚金在妖狼 windup 中触发 overcome、interrupted=true、转 recover、本次未伤玩家 | `combat_m2::metal_overcomes_wood_mark_and_interrupts_non_boss_windup`；窗口实机多次 `overcome:wood>metal`/`overcome:fire>water` | **通过** |
| 6 | 首领免疫打断但吃增伤 | 狼王 windup 中金破木：overcome、bonus>0、interrupted=false | `combat_m2::overcome_does_not_stagger_a_boss_but_still_deals_bonus_damage` | **通过** |
| 7 | 寒滞减速 | 寒潮命中留水印+chill；20 tick 追击位移约540（正常840） | `combat_m2::xuanbing_applies_chill_and_slows_enemy_chase` | **通过** |
| 8 | 回春回血/祛毒/满血拒绝 | 木灵根标准角色 +119；真实毒雾满血可祛毒；满血无异常拒绝且不扣灵力 | `combat_m2::rejuvenation_*` 两项 | **通过** |
| 9 | 至少两种可玩打法 | 木火相生回灵续航 vs 金木相克破招抢攻；真实 E2E 同时打出共鸣与破招 | `docs/DESIGN.md` §3；`artifacts/e2e_m2.log` `reaction_log`；Rust 7 项 | **通过（原型深度）** |
| 10 | UI 可读/不溢出 | 八格技能栏五行徽记；灵印徽记/剑虹/灵环/飘字；道法图鉴720p内；行囊24条压力布局674px且独立滚动 | `ui_smoke.gd` 42 PASS；E2E 75 PASS/33截图 | **通过** |
| 11 | 回归与确定性 | M1/M3/M4 路径、三槽存读档、回放夹具、无头验收均通过 | `cargo test` 80 passed；`dhx replay` hash `ae04b33e…`；E2E 读档恢复 | **通过** |

**M2 未做 / 未验证**：Summon/Teleport/Channel、持续引导技能、更多控制状态/新首领、功法战斗被动、技能熟练度、大样本数值平衡；人工目视审美验收；Web/Linux 桌面图形/性能压测/审计工具。M2 验收结论为“原型战斗扩展已实现并通过当次验证”，不等同于正式发行版内容规模。

## 3.1 v0.5.0 功法战斗被动与五行异兽验收（当前）

| # | 验收项 | 要求与证据 | 结论 |
|---:|---|---|---|
| 1 | 被动数据可配置/校验 | `TechniqueCombat` 四门功法有值、摘要可读；内容加载4项通过，注册表拒绝非法范围/无元素声明；`rules` 单测2项 | **通过** |
| 2 | 主修资格与防伪造 | 仅已学且有效主修生效；`combat_builds::yinqi_passive_raises_mana_pool_and_tampered_active_is_ignored`；真实 E2E 灵力上限156→176 | **通过** |
| 3 | 四门被动真实生效 | `combat_builds` 前四项：长春气血380/治疗100→254、焚天攻击22/火球增量、金刚气血400/防御15/护盾87 vs73、引气灵力176；E2E 换修长春后上限330→370 | **通过** |
| 4 | 换修/读档不免费恢复 | `switching_techniques_recomputes_stats_without_free_heal_or_mana_refill`：hp100/mp100保持，380/156↔340/176，读档保留；E2E 冲关后真实读档恢复 | **通过** |
| 5 | 加成顺序与口径 | 直接元素增伤仅匹配主修且先于灵印；治疗/护盾各走对应分支；`combat_m2.rs` 7项回归；`resonance:wood>fire` 在 E2E 真实触发 | **通过（Rust 对比测试）** |
| 6 | 火狐/残傀数据与克制 | 6敌/25物品/林17敌加载断言；火狐受水系伤害并寒滞、残傀受火系伤害并留火印；位置经地图BFS可达且不在主线 | **通过（权威逻辑/数据）** |
| 7 | 新异兽界面与手感 | 行囊/图鉴提示由 `smoke`/`ui_smoke` 验证；新敌造型加载无脚本错误；未纳入窗口E2E主线战斗或截图，未人工目视/手感试玩 | **部分验证** |
| 8 | 既有闭环回归与确定性 | Rust89通过；夹具重生成 `1b43ff3a…d42055`；E2E77 PASS/0 FAIL/33截图/exit0；smoke25、ui_smoke43、空转180帧 | **通过** |
| 9 | 发行产物 | 本地Windows/Linux包构建、导出自检、安装→自检→卸载记录见 [RELEASE.md](RELEASE.md)；未上传 | **通过（本地）** |

**v0.5.0 未做 / 未验证**：新异兽专项目视与手感评审、实际新敌完整实战E2E；功法技能树/熟练度/多主修/主动技；新素材生产配方；大样本数值平衡；人工目视审美；Linux 桌面图形/Web/macOS/性能压测/审计工具。验收结论为“主修被动与两只可选精英原型已实现并通过当次自动化验证”，不等同于正式发行版内容规模。

## 3.2 v0.6.0 石灯渡工坊验收（当前）

| # | 验收项 | 证据 | 结论 |
|---:|---|---|---|
| 1 | 配方可配置/引用完整/无环 | `recipes.toml` 5条；内容测试 items28/recipes5/两工位/新效果/装备；registry校验与Kahn | **通过（正常数据）**；非法配方逐项负例未单测 |
| 2 | 托管与精确工期 | production 测试1：扣料扣钱、299未成、300入包、仅对应产物；门禁97项 | **通过** |
| 3 | 材料有真实用途/新消耗品与装备 | 赤羽丹链+RestoreBoth 70/70一次；赤羽法衣四项加成；傀心玄甲防+12血+50且不治疗 | **通过（Rust公开API）** |
| 4 | 取消/失败校验 | 工作期全额返还；未知/不在工位/缺料/缺钱/已有任务均拒绝且不扣资源 | **通过** |
| 5 | 满包不丢失/不复制 | 30件满包完工留ready、取消被拒、领取被拒仍保留、腾格后读档领取成功 | **通过** |
| 6 | 存档恢复与旧JSON缺省 | 托管任务往返剩余工期439；精确540完工；移除craft_job字段反序列化None可读 | **通过** |
| 7 | 工坊界面 | smoke27、ui_smoke48：真实面板、5配方、离站禁用、完工领取启用、h471≤700；主场景/窗口无新脚本错误 | **通过（无头节点/布局）**；未真实窗口走位操作 |
| 8 | 既有闭环回归 | Rust旧89项、窗口E2E77 PASS/0 FAIL/33截图/exit0、夹具重生成CLI9项 | **通过** |

**v0.6.0 未验证**：真实窗口工坊操作/截图、人工手感与审美、经济平衡、非法配方负例逐项、失败产物/技能加成/批量/NPC生产/动态市场/资源再生/洞府；Linux桌面图形/Web/macOS/性能/审计。结论为“共享生产首切片已实现并通过当次自动化验证”。

## 3.3 v0.7.0 功法熟练度验收（当前）

| # | 验收项 | 证据 | 结论 |
|---:|---|---|---|
| 1 | 五档配置与纯规则 | `[proficiency]`门槛/倍率/减免；rules单测边界、舍入、最低0；registry范围/递增校验 | **通过** |
| 2 | 打坐/实战积累与升档 | mastery测试2：打坐60满秒→小成，匹配青元+2；测试4不匹配/未主修不增长；`TechniqueMasteryUp`与`mastery_log`接线 | **通过（Rust+合成UI绑定）** |
| 3 | 被动缩放/消耗差异 | 测试2引气上限176→178、耗蓝-1且实际扣11；测试3大成长春上限+8、治疗154→162、同系-2且实际扣20，异系不变；rules全字段110%/150% | **通过** |
| 4 | 封顶/换修保留/读档 | 测试5化境840上限186、全神通-4、到顶不再涨；换修保留840/59，新主修继续升小成；快照重载保留；未知ID过滤、旧JSON空表 | **通过** |
| 5 | 界面720p | smoke28、ui50；熟练度行文本正确，已学一行h682、24条压力h666、滚动178px；HUD读实际耗蓝 | **通过（无头真实节点+合成视图）**；未真实窗口长时打坐实拍 |
| 6 | 既有回归 | Rust103通过；真实simulate重生成夹具CLI9项；窗口E2E77 PASS/0 FAIL/33截图/exit0 | **通过** |

**v0.7.0 未验证**：真实窗口长时打坐升档与人工目视/手感、经济与成长平衡、每门专属分支/段数/主动技、训练NPC/丹药加速/离线成长；Linux桌面图形/Web/macOS/性能/审计。结论为“熟练度五档成长首切片已实现并通过当次自动化验证”。

## 4. 验收复跑（PowerShell）

```powershell
.\scripts\check.ps1          # fmt + check + clippy + test + release + 同步数据/扩展 + Godot 冒烟
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd   # 实机端到端
```