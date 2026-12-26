# 研发路线（ROADMAP）

## 0.10.0 · 宗门往来（战后议盟）

本轮目标是让门人出使和援药真实影响战后盟约，并让新阵营参加下一轮战事。玩家可在宗门往来中核对六对好感和出访去向。下一阶段可连接山道与山门的实际行程，加入途中遇险、迟到和返程，保持世界日结独立于地图加载。

## 0.9.0 · 宗门风云

本阶段以无人干预的学功、收徒、突破、死亡及灵脉易主为验收目标。已补上战略层战时伤亡与递补归院；后续扩展跨区迁居、战场实时交锋及多宗外交。


> 依据设计稿 §15，按 2026-12-20 实际状态标注。状态口径：**已完成 / 已实现并通过当次验证 / 进行中 / 未开始**。数值与测试证据以源码、[TEST_REPORT.md](TEST_REPORT.md) 为准。

## 当前状态总览

| 里程碑 | 目标 | 状态 | 说明 |
|---|---|---|---|
| M0 | 需求、选型、工程初始化、桥接探针、素材登记 | **已完成** | Cargo 6 crate、Godot 4.7.2 便携版、gdext 0.5.6、许可登记 |
| M1 | 首个可玩垂直切片 | **已完成（v0.1.0）** | 建角→接榜→战斗→穿戴→首领→领奖→存读档；后续版本持续回归 |
| M3 | 修炼与突破 | **已完成（v0.2.0）** | 功法门槛在 M4 接入；打坐/闭关/冲关/寿元 |
| M4（世界与修仙生态） | 功法、村庄扩大、屋舍可入、NPC 日程与话题 | **已完成（v0.3.0）** | 4 门功法、7 位 NPC、7 张地图（5 间室内）；未实现宗门/坊市/天劫 |
| **M2** | **战斗扩展：技能组件、五行、≥2 种打法** | **已完成（v0.4.0）** | **6 种组件（新增 Beam/Heal）、3 种状态（新增 Chill）、8 式神通覆盖五行；灵印/相生共鸣/相克破招；道法图鉴与八格技能栏；7 项新集成测试与实机验证** |
| M2+（战斗纵向） | 功法战斗被动、新元素敌人与掉落材料 | **已完成（v0.5.0）** | **四门功法主修被动贯通派生属性/元素伤害/治疗/护盾；赤焰妖狐与玄铁残傀两只可选精英；7 项新集成测试、Godot 断言与窗口回归（详见 TEST_REPORT）** |
| M2+（功法熟练度） | 五档成长、被动缩放、耗蓝减免 | **已实现并验证（v0.7.0）** | 入门/小成/大成/圆满/化境；打坐+1/匹配主动神通+2；四门独立进度与存读档；Rust mastery5项+rules1项、smoke28、ui50；专属分支/新段数/主动技未做 |
| M8 生产首切片 | 共享配方执行器、炼丹与炼器 | **已实现并验证（v0.6.0）** | 药铺丹炉/铁匠铺锻炉、5配方、3新物品；托管/计时/取消返还/满包暂存/存读恢复；Rust production 8项与Godot冒烟。动态市场、资源再生、洞府、失败产物等未做 |
| M4（开放世界） | Chunk、种子生成、秘境、通用世界时间批量推进 | 未开始 | 与上方已完成的“M4 世界与修仙生态”是设计编号复用；当前只有手工地图 |
| M5 | NPC 自主生态、关系与历史 | 部分完成 | 8 人生计、邀饭与离图结算已实现。待做迁徙、家庭与职业路径 |
| M6 | 宗门与势力经营 | 部分完成 | 两处分院、外门传功、日结与夺卷已实现。待做晋升、招募、领地与外交 |
| M7 | 因果、战争与动态剧情 | 未开始 | 当前仅功德/业障账本与单悬赏 |
| M8 | 经济、交易、生产、洞府、阵法、驭兽 | 未开始 | 设计稿 §7 |
| M9 | 天劫与飞升结局 | 未开始 | 设计稿 §8 |
| M10 | 内容与美术（数量目标、国风视觉、音频） | 未开始 | 当前为程序化水墨 UI + CC0 像素怪物占位；无音频 |
| M11 | 稳定与性能（10000 NPC、基准、压测） | 未开始 | 无 bench/压测数据 |
| M12 | 发布（Linux/Windows 包、Web 决策、清单） | 未开始 | 已有本地打包脚本；公开发布须单独授权，Web 未验证 |

## M2（v0.4.0）已完成清单

| 能力 | 位置 | 验证 |
|---|---|---|
| `SkillEffect::Beam/Heal`、`StatusKind::Chill` 类型与严格校验 | `crates/dhx-content/src/{types,registry}.rs`、`data/skills.toml` | `dhx-content` 测试（8 技能、五行覆盖、Beam/Heal 匹配） |
| 直线剑气遇墙截断、半宽+目标半径命中、稳定 id 顺序 | `crates/dhx-sim/src/util.rs::{beam_endpoint,in_beam}`、`systems.rs::resolve_cast` | `util` 单测；`combat_m2::gengjin_beam_pierces_multiple_enemies_and_marks_them` |
| 回春治疗/亲和/上限/驱散/满血拒绝 | `systems.rs::{start_cast,resolve_cast}` | `combat_m2::rejuvenation_*` 两项 |
| 寒滞减速与状态显示 | `systems.rs::sys_enemy_ai`、`view.rs` | `combat_m2::xuanbing_applies_chill_and_slows_enemy_chase`（20 tick 位移约 540 而非 840） |
| 五行灵印、相生共鸣（增伤/回灵）、相克破招（增伤/打断/首领免疫） | `rules.rs::{reaction_between,scale_bp}`、`systems.rs::damage_enemy` | `rules` 单测；`combat_m2` 四项反应/打断测试 |
| 视图 `mark` 与新事件 `BeamFired/ElementReaction` | `dhx-model/src/{view,event}.rs`、`dhx-sim/src/view.rs`、`dhx-godot` | Godot `smoke.gd`；窗口 E2E 日志 |
| 八格技能栏、五行徽记、剑虹/灵环/飘字、B 道法图鉴 | `godot/scripts/{skill_slot,hud,world_view,game,panels}.gd` | `ui_smoke.gd`（八格、图鉴八卡、视口内）；窗口 E2E（B 图鉴截图、真实 T/V/X 与连携） |
| 回放夹具重新生成与 CLI 回归 | `fixtures/m1.replay.json` | `dhx-cli` 9 项通过；`simulate` `reload_verified=true` |

## v0.5.0 已完成清单（功法战斗被动与五行异兽）

| 能力 | 位置 | 验证 |
|---|---|---|
| `TechniqueCombat` 数据/校验/摘要：四门功法各带被动，非法数值或元素增伤缺元素要求被拒 | `dhx-content/src/{types,registry}.rs`、`data/techniques.toml` | `rules` 单测；`dhx-content/tests/load_data.rs`；`dhx-sim` 编译/全测 |
| 主修资格、派生属性重算、换修不补血蓝、读档保留与伪造 id 防护 | `rules::{active_technique_def,derived_stats_with_technique}`、`systems::{learn_technique,set_technique,recompute_player_stats}`、`game.rs::from_save` | `combat_builds.rs` 前 5 项；E2E 引气诀/长春功真实切换上限断言 |
| 直接元素伤害加成先于灵印连携；回春/灵盾加成仅作用于对应技能 | `systems::{damage_enemy,resolve_cast}` | `combat_builds.rs` 四门被动与伤害/治疗/护盾量断言；`combat_m2.rs` 7 项回归 |
| 火狐/残傀数据、元素克制、掉落与地图支路 | `data/{enemies,items,maps}.toml`、`scripts/gen_maps.py` | 内容加载 25 物品/6 敌/17 林敌；`combat_builds.rs` 火狐受水伤与寒滞、残傀受火伤并留火印 |
| 行囊被动摘要、道法图鉴异兽提示、程序化新造型 | `panels.gd`、`world_view.gd`、`view.rs`、`TechniqueView.combat_summary` | `smoke.gd`、`ui_smoke.gd`；新造型仅静态代码与运行加载覆盖，未做专项目视/截图验收 |
| 回放夹具/版本/安装器同步 | `fixtures/m1.replay.json`、Cargo/桥接/导出/NSIS/脚本 | `dhx replay`；全量门禁；本地安装包记录见 RELEASE |

## v0.5.0 已知缺口 / 后续候选

- 功法仍只有单主修、固定数值被动；无熟练度、技能树、功法专属主动技、多功法搭配代价；未做大样本数值平衡。
- 新异兽只有赤焰妖狐/玄铁残傀两种原型，未加新首领或抗性专属机制；新素材暂无炼器/炼丹用途，也未加入悬赏。
- 未实现 Summon/Teleport/Channel、持续引导、技能熟练度；敌人 AI 仍为有限状态机；主路径与旧敌回归通过自动化验证，新异兽实际手感需人工试玩。

## M2 已知缺口 / 后续候选

- 未实现 Summon/Teleport/Channel、持续引导类 Beam/AreaEffect、更多控制状态与技能熟练度；技能数 8 仍远低于 EA 目标 50。
- M2 时“功法只作用于修炼、敌人 4 类”的缺口已在 v0.5.0 部分填补（主修被动 + 2 新精英），完整技能树/新首领仍未实现。
- 五行连携初值（5s 灵印、+20%/+15%、回灵 5、失衡 0.8s、减速 35%）未经大规模数值平衡模拟。
- 瞬时战斗状态不入存档；读档后冷却/灵印/寒滞清空为既有边界。

## 后续依赖关系（简述）

- 开放世界 M4 依赖通用 `AdvanceWorld{duration,reason}` 到期事件模型，而不仅是闭关按日结算。
- M5 依赖稳定 NPC 状态、离图缓存与时间推进；M6/M7 依赖 NPC/宗门成员与账本；M8 依赖市场/生产；M9 依赖境界与因果账本。
- M10–M12 贯穿内容、性能与发布门禁；任何新增第三方素材须先核实许可并登记 [ASSETS.md](ASSETS.md)。
