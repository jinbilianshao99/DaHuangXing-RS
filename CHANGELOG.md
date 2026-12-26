# 变更记录（CHANGELOG）

## 0.10.0 · 宗门往来（2026-12-26）

- 四宗分别记住彼此的交情（六对好感）。停战期满的次日按好感、药库余缺与灵脉归属重议盟约，可重组同盟；新归属影响下一场灵脉战、援药、伤亡与玩家战力。
- 每名使者只前往一座目标山门，当天只在该山门的出勤牌出现；修复使者在同一天现身两座山门的问题。旧档的在途使者会补上目的地。
- 从「宗门风云」打开「宗门往来」，可查当日行程、六对宗门好感与同盟归属。
- 本版同时首次发布原 0.9.0 开发版内容：四宗扩图（雾汀谷 56×40、四座山门各 44×32）、外门→内门→真传→长老职级晋升与权限、玩家宗门战兵力、山门差事出勤与使者、盟内援药与停战。

## 开发中 · 四宗外交（已并入 0.10.0）

- 新增每日差事、盟内调药、出使修好与战后停战。守山和运粮会影响战力，战后药库储备决定能否保全伤员。
- 宗门风云显示两盟关系、停战倒计时与个人差事。旧档缺省关系为中立，次日开始安排差事。
- **差事出勤与使者**：`Society.duties`（serde default，与 `assignments` 同键）记录结构化差事；山门地图的门人按当日差事出现在药田、藏经阁前、山门、仓廪或环山道，对话显示今日差事；出使者离开本山门，在对盟山门以「使者」牌出现。旧档缺 `duties` 可读，次日补齐；`restore` 拒绝 `duties` 与 `assignments` 不一致的存档。

## 0.9.0 · 宗门风云

两座山门开放。新增六日招新周期、村民与值守弟子修行、寿尽退场、灵脉争夺和战争消耗。按 N 进入宗门风云。旧版官方内容摘要匹配的 0.7、0.8 存档可迁移。

### 本轮扩图与四宗（v0.9.0 后续）
- 雾汀谷扩为56×40，新增南麓灵草坡、泉眼灵晶等采集点；四座山门各44×32（青玄剑宗、天工阁、百草灵谷、万兽山），按主题布置剑坪/器坊/药圃/兽栏与环山道。
- 宗门由两宗扩为四宗，分两同盟：青玄剑宗+天工阁、百草灵谷+万兽山；招新、修行、值守递补与灵脉战争按同盟结算。
- 新增《天工解谱》《万兽驯经》及秘籍、驻守弟子和掉落；桥接/UI 动态列出四宗药库、名册与传承。
- 从工作区 `游戏素材` 导入五张 CC0 Pixel Frog 怪物序列帧（Slime/Turtle/Bee/Mushroom/Bat）用于新敌与残傀/妖狐；未将许可不明的 dungeon/大素材包入库。
- 迁移白名单改为按旧版官方摘要（0.7/0.8）读取，不再依赖当前摘要常量；旧档损坏仍拒绝。

### 本次深度审查修复与增量
- **修复递补弟子入错山门**：`society::next_day` 原先按名册序号奇偶择师，递补 `adept.bailu` 会拜入青玄剑宗，导致百草灵谷长期缺值守且游修不再出现在本门。现在 `adept.<key>` 优先回到自己对应 `HALLS` 分院，普通村民仍按库存与人数权衡；递补与战殁写入大事记。
- **修复空缺席位冻结已开战事**：原逻辑在 `strength` 任一方为 0 时直接返回，导致 `war_days` 永不计时。现在仅暂缓新争端升级；已开战事逐日扣军需并倒计时，结束时兵力占优方获胜，两院皆无人时原守方保留灵脉。
- **战殁记账一致**：死亡门人先减少入门偏好中的在册人数；战后败方折损境界最低门人，复用 `Practitioner.died` 与 `midnight` 结算，村民同步退出村账活动、清缓存并在当前地图消失，战殁存档通过读档一致性校验。
### 跨区迁居（本轮迭代）
- 村民拜师后迁入对应山门：`Practitioner.home_map` 记录山门地图，村账 `Resident.relocated=true` 冻结收支与活动；午夜同步标记迁出、移除当前地图实体与行程缓存，读档校验两者一致。
- 迁居者不再出现在石灯渡地图、村账活动名单或请客列表；村民迁居后也不会误入另一宗门。战殁/寿尽者清空 `home_map`，避免“已死却仍迁居”的矛盾存档。
- 修复长时推进后快照往返哈希漂移：迁居实体此前只阻止读档重生，原地图实体仍留在快照，读档后消失；现在午夜即从当前地图移除。
- 回归：`relocated_villager_leaves_village_account_and_reads_back`、`sect_assignment_records_the_sect_home_map`；全工作区 131项通过。
### 职级权限与宗门战兵力（本轮迭代）
- 捐药按职级提升：外门3株、内门6株、真传9株、长老12株，药库上限仍24；请授本门功法门贡降至 3/2/1/1。UI按钮随职级显示实际数量。
- 玩家本门境界与职级按 `1 + 境界索引×3 + 职级×2` 计入本宗兵力，参与灵脉战争胜负；玩家未拜师或不在本宗时不贡献。
- 回归：`rank_unlocks_larger_donation_and_cheaper_study`、`player_rank_contributes_to_sect_war_strength`。
- **职级晋升**：新增 `SectAction::Promote` 与 `SectLedger.member_rank`（serde default）：外门→内门→真传→长老，晋升需 15/45/90 点门贡及炼气/筑基/结丹，扣贡后发出 `SectRankUp`；退出师门清空职级与门贡。
- UI 行囊宗门面板与观人札记显示职级，未到长老时提供晋升按钮；桥接 `get_sects()` 暴露 `member_rank`。
- 回归：`promotion_requires_contribution_and_realm_and_persists`，覆盖晋升、境界/门贡不足、职级已满、辞门清零与存档往返。
- **回归测试**：新增 `crates/dhx-sim/tests/society_regressions.rs` 3项（递补归院、空缺不冻结战事、败方伤亡与村账/读档一致），全工作区 Rust 129项通过。


## 0.8.0 · 雾汀问道

- 新增雾汀谷、七个采集点、两处分院与三卷高阶传承。允许拜师换功、战斗夺卷与独行拓印。
- 调息只恢复和温养熟练度。行功以材料、时间、主修和灵脉结算，冲关扣石。安全休整会推进一天。
- 新增村民生计、请客、观人札记及门派日结。修复离图行程丢失和读档后不足一分钟的时间漂移。
- 新增建筑、村民、植被与地表贴图，调整技能栏、功法滚动列表、行功录。支持指定 0.7.0 内容的存档升级。

格式参考 Keep a Changelog；版本遵循语义化版本。

## [0.7.0] — 功法熟练度：五档成长、被动缩放与耗蓝减免（2026-12-19）

### 新增
- **五档熟练度**：`ProficiencyRules`（`techniques.toml` 的 `[proficiency]`）：门槛 `[0,60,180,420,840]` 对应入门/小成/大成/圆满/化境；被动倍率基点 `[10000,11000,12000,13000,15000]`；匹配神通耗蓝减免 `[0,1,2,3,4]`；打坐每满60 tick +1、匹配主动神通成功结算 +2。registry 校验门槛从0严格递增有界、倍率不下降、减免不下降有界、获取量1..=100。
- **权威规则**：`rules::{mastery_rank,mastery_progress_bp,scaled_combat,active_scaled_combat,technique_matches_element,mastery_cost_discount_for,effective_mana_cost}`。被动按档位缩放既有 `TechniqueCombat` 各字段（气血/灵力/攻防、元素增伤、治疗、护盾加成），走 `scale_bp` 整数舍入；通用引气诀匹配任意元素主动神通并减免全部神通耗蓝，限定元素功法仅匹配/减免同系；普攻仍0耗蓝。
- **积累与生效**：`sys_meditate` 满1秒为当前有效主修 +1（血蓝满也增长）；`resolve_cast` 在主动神通成功结算后给匹配主修 +2（被拒绝施法不加）。跨档即时重算派生属性，不补满当前血蓝；熟练点封顶化境门槛，到顶不再发事件。`start_cast` 按当前档位实际扣除减免后的灵力；`damage_enemy`、治疗、护盾使用缩放后的主修被动。`learn/set/equip/unequip/from_save` 继续共用重算入口。
- **持久化**：`PlayerSave.technique_proficiency: BTreeMap<String,u64>` serde default；读档仅保留已习得且注册表存在的ID并封顶；旧JSON无字段按空表；`save_schema` 仍为3。
- **事件/视图**：`EventKind::TechniqueMasteryUp{technique,name,rank,label}`；`TechniqueView` 增 `proficiency/mastery_rank/mastery_label/mastery_next_threshold/mastery_progress_bp/mastery_bonus_bp/mastery_cost_discount`，`combat_summary` 改为当前档位缩放后的被动；`SkillView.mana_cost` 为当前实际耗蓝。桥接版本0.7.0，无新方法/命令。
- **界面**：行囊已习得功法卡片新增 `TechniqueMastery_<id>` 显示熟练档位、进度、被动倍率、匹配耗蓝减免；HUD技能栏自动显示减免后耗蓝；`game.gd` 增 `mastery_log`。收窄行囊左右滚动视窗最小高度，给熟练度行留出720p空间（实测已学一行h682、24条物品压力h666、滚动区178px）。
- **测试**：新增 `crates/dhx-sim/tests/mastery.rs` 5项（初始入门、打坐+匹配施法升档与实际扣蓝、大成缩放被动/治疗/仅同系减免、仅匹配元素增长、化境封顶/切修保留/读档/旧JSON）；`rules.rs` 增熟练度纯规则单测；smoke/ui_smoke扩展。

### 变更
- 版本统一0.7.0（Cargo/lock、桥接、导出、NSIS、Linux header、打包脚本、安装器README/NOTICES）。
- 回放夹具按真实 `simulate --seed 2026` 重生成：`0d6c33b34304f8d3d2f8eec9a63fcd5814cfd560178d0a3f1404d93685ac049d`；digest `9a09f3a5f252b7bcd1631649090cdc3fa7f9768c348ba3370bdb4787921dacf0`；ticks17283、karma30、copper493、picked24/equipped7/kills16/deaths1、reload_verified=true。
- 未新增第三方素材或依赖；当次测试/发行结果见 `docs/TEST_REPORT.md`、`docs/RELEASE.md`；未提交/推送/上传。

## [0.6.0] — 石灯渡工坊：共享生产执行器、炼丹与炼器（2026-12-19）

### 新增
- **共享配方执行器**：新增 `data/recipes.toml`（第8个内容文件）、`RecipeDef{station,copper,duration_ticks,inputs,outputs}`、`StationKind::{AlchemyFurnace,Forge}`；registry 校验工期/成本/数量、输入须材料或消耗品、产物须装备或消耗品、重复条目与配方产出→投入循环依赖。
- **五条真实配方**：丹炉（药铺）炼金创药（灵草×2＋8铜钱，4秒）、回气丹（灵草×2＋10铜钱，5秒）、赤羽回元丹（火狐尾羽×1＋回气丹×1＋灵草×1＋15铜钱，8秒）；锻炉（铁匠铺）炼赤羽法衣（火狐尾羽×1＋幽影尘×2＋狼皮×1＋35铜钱，9秒）、傀心玄甲（玄铁傀心×1＋狼皮×2＋下品灵石×1＋45铜钱，10秒）。v0.5.0 的两种稀有材料正式有用途。
- **新物品3件（25→28）**：赤羽回元丹（新 `UseEffect::RestoreBoth{hp:70,mp:70}`，任一未满即可服用、只扣一枚）；赤羽法衣（衣甲：攻+3/防+5/血+15/灵+25）；傀心玄甲（衣甲：防+12/血+50）。装备模板12→14，消耗品2→3。
- **托管与结算**：`Command::{StartCraft,CancelCraft,ClaimCraft}`、事件 `CraftStarted/Completed/Cancelled/Claimed`、`PlayerSave.craft_job: Option<CraftJobSave>`。开工校验工位/材料/铜钱/单一任务后原子扣料扣钱；`sys_production` 在 `sys_clock` 后按 tick 结算，满工期自动入包。背包已满时成品留工位 `ready=true`，清理后须回对应工位领取；工作期取消全额返还，待领取时禁止取消。读档只接受配方存在且工期一致的托管任务。
- **界面**：药铺 `cabinet.herb` 改为 `alchemy_furnace` 丹炉，铁匠铺 `anvil.forge` 改为 `forge` 锻炉，G 打开新「石灯渡工坊」面板：配方列表、材料持有/需求、铜钱与工期、进度条、取消/领取按钮、禁用原因；`world_view.gd` 程序化绘制丹炉/锻炉；`game.gd` 记录 `production_log`。
- **测试**：新增 `crates/dhx-sim/tests/production.rs` 8 项（精确工期与托管、赤羽丹链与双回复、傀心玄甲入包/装备增量、赤羽法衣、取消返还、工位/材料/铜钱/单任务校验、满包暂存与领取、存档往返/旧JSON缺省）；内容/桥接/UI 冒烟扩展。

### 变更
- 版本统一 0.6.0（Cargo/lock、桥接、导出、NSIS、Linux header、打包脚本）；回放夹具重生成 `0f743bae73d79a5e77e45524e2cf598528684f1ad7d527fb737978304caef096`，内容 digest `8be14192db0148dab4a117583e8b7e199cfb9f4b8a4fe59b32c9818e9955e24f`。
- `save_schema` 仍为3，新 `craft_job` 带 `#[serde(default)]`；内容 digest 变化仍拒绝旧档，无迁移。
- 本轮未新增第三方素材；新增表现均程序化绘制。最终测试计数、门禁与安装包验证以 `docs/TEST_REPORT.md`、`docs/RELEASE.md` 当次记录为准；未提交/推送/上传。

## [0.5.0] — 功法战斗被动与五行异兽（2026-12-19）

### 新增
- **功法战斗被动**：`TechniqueCombat`（`max_hp/max_mp/attack/defense/element_damage_bp/heal_bonus_bp/shield_bonus_bp`）作为 `TechniqueDef.combat` 可选字段；`data/techniques.toml` 四门功法均配置被动：引气诀灵力上限 +20；长春功气血上限 +40、木系直接伤害 +10%、回春治疗 +30%；焚天诀灵力上限 +10、攻击 +2、火系直接伤害 +20%；金刚诀气血上限 +60、防御 +5、灵盾术护盾 +20%。注册表校验数值范围及“元素增伤必须声明元素要求”。
- **资格与重算规则**：仅已研习且当前主修的功法生效；`rules::{active_technique_def,derived_stats_with_technique}` 统一资格/派生，研习首门自动主修、换修、穿脱与读档后重算。提高上限不免费补当前气血/灵力，降低只截断；未研习的伪造主修 id 被忽略。
- **结算接入**：`damage_enemy` 对与主修元素匹配的直接伤害先乘功法加成，再计算旧灵印相生/相克；`resolve_cast` 的回春治疗与灵盾护盾分别应用对应加成后再乘灵根亲和并封顶。连携事件增量口径不变，持续伤害不享受直接元素增伤。
- **新异兽**：`data/enemies.toml` 增赤焰妖狐（火·远程·灼烧·弱水）与玄铁残傀（金·近战高血高防·惧火），敌人 4→6；`gen_maps.py` 在黑风林北侧支路 `(52,18)` 与南侧乱石 `(46,41)` 各置一只可选精英，黑风林敌人15→17（含首领），主线与悬赏目标不变。
- **新材料**：`data/items.toml` 增火狐尾羽（罕见，狐70%掉落）、玄铁傀心（稀有，残傀必掉），物品23→25；目前为可收藏的材料，尚无生产配方消耗或出售系统。
- **界面/视图**：`TechniqueView.combat_summary`；行囊功法卡片显示 `战斗：…` 摘要（稳定节点 `TechniquePassive_<id>`），研习/换修提示带被动摘要；道法图鉴与林间话题补异兽位置/弱点提示；`world_view.gd` 原创程序化绘制两种新敌造型。桥接版本 `0.5.0`，方法/命令/事件不变。
- **测试**：新增 `crates/dhx-sim/tests/combat_builds.rs` 7 项（四门被动、换修不补、读档、伪造主修、火狐受水系伤害/寒滞、残傀受火伤并留火印）；`rules.rs` 增派生与摘要单测；扩展内容/玩法/桥接/UI/E2E 断言。E2E 机器人增有界无进展脱离与诊断，仅测试脚本变更。

### 变更 / 修复
- 版本统一升至 0.5.0（Cargo workspace/lock、桥接常量、导出预设、打包脚本、NSIS、Linux header、安装器文案/声明）。
- 回放夹具按 v0.5.0 真实 `simulate --seed 2026` 重生成：`state_hash=1b43ff3a6c358c2ee3a75e4668ce9e2aa98d8b474bf13969e691fe15bed42055`，`ticks=17283`、`karma=30`、`copper=493`、picked24/equipped7/kills16/deaths1；`completed/boss_defeated/quest_claimed/reload_verified` 均 true。
- 本轮未引入新第三方素材；新敌为自绘，旧 CC0 怪物贴图与许可声明不变。
- 本地安装包与最终测试计数见 `docs/RELEASE.md`、`docs/TEST_REPORT.md`；本轮未提交、未推送、未上传 GitHub。

### 兼容性
- `save_schema` 仍为 3；存档只含已学/主修 id 与当前血蓝，派生上限在研习、换修、穿脱、读档时重算，不保存瞬时战斗状态。
- 内容 digest 变化后旧 digest 存档仍明确拒绝，无迁移；`TechniqueView` 仅增可选输出字段，桥接方法、命令与事件签名不变，但 GDExtension 与 Godot 脚本仍须同版本配套发布。

## [0.4.0] — M2 战斗扩展：八式神通与五行连携（2026-12-19）

### 新增
- **技能组件扩展**：`SkillEffect` 新增 `Beam{range,width}`（瞬发直线贯穿，遇墙即止）与 `Heal{base,spirit_bp}`（回血并驱散异常）；`StatusKind` 新增 `Chill`（寒滞，移动速度 ×0.65，不造成持续伤害）；`data/skills.toml` 校验新增射程/宽度/治疗系数边界。
- **新神通**：庚金剑气（T·金·8 格直线贯穿所有可见敌人）、玄水寒潮（V·水·范围弹道并施加寒滞）、回春诀（X·木·回复 `45+神识×1.2` 并驱散中毒/灼烧/寒滞，满血且无异常时拒绝且不扣灵力）。灵盾术改为土元素，护盾量受土灵根亲和加成。技能总数 5→8，覆盖金木水火土。
- **五行灵印与连携**：元素伤害命中存活敌人留下 5 秒灵印；旧印生新法（相生·共鸣）本次伤害 ×1.20 并回灵 +5；新法克旧印（相克·破招）本次伤害 ×1.15，打断非首领前摇/冲锋并失衡 0.8 秒，首领免疫打断但承受增伤；连携消耗旧印，同元素刷新，其他组合替换。纯规则 `reaction_between/scale_bp` 位于 `crates/dhx-sim/src/rules.rs`。
- **权威模拟**：`systems.rs` 支持 Beam/Heal 结算；`damage_enemy` 统一结算灵印、连携增伤、回灵、打断；敌人 AI 移动读取寒滞；`util.rs` 新增 `beam_endpoint/in_beam`。无新增依赖。
- **桥接与视图**：`EntityView.mark`（元素/汉字/剩余 tick）；新领域事件 `BeamFired`、`ElementReaction{target,previous,incoming,reaction,bonus_damage,mana_restored,interrupted}`；桥接版本 0.4.0；命令格式不变。
- **界面**：底部技能栏 5→8 格（4×2），每格显示五行徽记/汉字、冷却、灵力；HUD 提示加入 B 道法；新增 `B` 道法图鉴（八式神通卡片、相生相克规则、实战连招），720p 内完整显示；世界视图绘制敌人灵印徽记、剑气剑虹、连携灵环/飘字；`game.gd` 新增 T/V/X 输入、beam/reaction 事件表现与诊断日志 `beam_log/reaction_log`。
- **测试**：新增 `crates/dhx-sim/tests/combat_m2.rs` 7 项（直线贯穿两敌并留印、木火共鸣增伤回灵、金克木打断非首领、首领免疫打断仍增伤、寒潮减速、回春祛毒、回春治疗量/满血拒绝）；`util.rs`、`rules.rs` 增单测；`smoke.gd`/`ui_smoke.gd` 扩展八格技能栏与道法图鉴；`e2e_play.gd` 增 B 图鉴、T/V/X 实战与真实连携日志检查。

### 变更 / 修复
- 版本统一升至 0.4.0（Cargo workspace、桥接、打包脚本、NSIS、导出预设）。
- **回放夹具修复**：工作树起始时 `fixtures/m1.replay.json` 的哈希与 M4 代码不一致导致 CLI 2 项失败；M2 完成后按真实 `dhx simulate --seed 2026` 重新生成：`ae04b33eb5f582dcaf134a1a61421d68ad3288b276645c312859d5c5adcc43ed`，karma 30、copper 486、ticks 16930。
- 内容 digest 更新为 `f538462268e777b8b0413c26b2ab3962208a066274dfbd4512a1046b91b048ce`；`godot/data/` 已同步。
- **修复行囊面板在物品增多时越出 720p**（实机 E2E 发现）：右侧物品 `ScrollContainer` 与左侧装备槽列改为固定高度视窗内滚动，空装备槽改单行显示；24 条物品压力布局下面板高 674px、物品列表 2562px 在 218px 视窗内滚动，功法「研习/设为主修」按钮保持在画面内。`ui_smoke.gd` 增 24 条物品布局回归；`e2e_play.gd` 点击滚动区按钮前调用 `ensure_control_visible`。
- **实机 E2E 脚本健壮性**：首领战重试与冲关概率事件不再假设固定结果——冲关成功校验升至筑基，失败校验修为/寿元/气血实际扣减且仍为炼气九层；掉落收集优先取首领必掉的《长春功》，避免追逐不可达残余掉落耗尽测试窗口。
- **本地发行包（未上传）**：`scripts/build_release.ps1` exit0，生成 v0.4.0 Windows NSIS 安装包、Linux 自解压安装器与 tar.gz 及 SHA256SUMS；Windows/Linux 导出版自检 `DHX_SELFTEST_OK`，Windows 静默安装到自定义目录→安装版自检→卸载目录清理，WSL Linux 安装→自检→卸载通过。修复 NSIS 脚本 UTF-8 BOM 被剥离导致的 `Bad text encoding`，安装器 README/header 文案更新为 v0.4.0/M2。详见 `docs/RELEASE.md`。
- 本轮未引入新的第三方素材；沿用既有 CC0 怪物贴图，新增表现均为程序化绘制。

### 兼容性
- `save_schema` 仍为 3；灵印/寒滞属于战斗瞬时状态，不入存档。内容 digest 变化，旧 digest 存档会被拒绝（无迁移）。
- 上一轮 M4 的未提交改动全部保留并随本轮一并验证。

## [0.3.0] — M4 世界与修仙生态（2026-12-19）

### 新增
- **功法系统**：`data/techniques.toml`（引气诀/长春功/焚天诀/金刚诀：品阶、入门境界、最高大境界、速度倍率、灵根要求）；`ItemKind::Manual` 与 `ItemDef.teaches`；`Command::LearnTechnique/SetTechnique`；事件 `TechniqueLearned/TechniqueSet`；视图 `player.techniques`、`player.active_technique`、`CultivationView.has_technique/technique_*`。
- **修炼需先修功法**：未修习功法时打坐不产修为（每 180 tick 提示一次），闭关被拒（`no_technique`）；冲关受功法 `max_realm` 限制（`technique_insufficient`）；灵根不合/境界不足时研习被拒（`wrong_element`/`realm_too_low`）。
- **秘籍物品**：`item.manual_yinqi`（村长话题赠）、`item.manual_changchun`（黑风狼王必掉）、`item.manual_fentian`（岑婆婆以 3 灵草交换）、`item.manual_jingang`（铁匠赠）。
- **地图扩展**：石灯渡 72×52（广场/主街/石桥/农田/水井/花丛/5 座房屋）、黑风林 84×60（15 敌人 + 首领）、5 间可进入室内（村长家/岑婆婆家/铁匠铺/药铺/石灯客栈）；`gen_maps.py` 重写并做可达性校验。
- **新图块 19 种**：`flower/stone_floor/wood_floor/rug/roof/fence/well/bed/table/chair/cabinet/bookshelf/stove/barrel/crate/pot/window/counter/herbs`（含碰撞与程序化绘制）。
- **门与石碑**：`InteractableDef.kind = door/sign`；`door` 与 `portal` 一样传送进/出房屋；`sign` 打开文本面板。
- **NPC 自主行动**：`NpcDef.greeting/routine/topics`；`sys_npc_ai` 按路线点走动、停留做事、循环下一站；`Npc` 组件记录 `current_stop/wait_until_tick/activity`；离图与存档保留 NPC 状态（`NpcStatesCache`、`SaveData.npcs`）。
- **NPC 话题互动**：`Command::Talk{npc, topic}`（需在 1.3 格内）、`EventKind::Dialogue`；一次性话题标记 `topic_flags`；物品条件与赠礼（扣灵草/赠秘籍/赠丹药）；视图 `npcs`（话题可用性、已谈标记、物品提示）。
- **UI**：NPC 对话面板（招呼语、活动、话题按钮、回应区）；行囊新增功法区（品阶/上限/倍率/门槛/「设为主修」）与秘籍「研习」按钮；HUD 显示主修功法或「未修习功法」提示；新图块与门/石碑绘制；NPC 头顶活动文本。
- **存档**：`save_schema` 3（`learned_techniques`、`active_technique`、`topic_flags`、`npcs`）。
- **测试**：`crates/dhx-sim/tests/world_m4.rs` 6 项；`cultivation.rs` 增 `cannot_cultivate_without_technique` 并改为先修功法；`ui_smoke.gd` 增 NPC 面板/功法列表断言；`e2e_play.gd` 增 NPC 对话→研习→主修功法流程并更新地图坐标。

### 变更
- 版本统一升至 0.3.0；回放夹具哈希更新为 `a10af14437047aebd8416458b18190b2011d130a086742196e37cb8dceffb6c6`（copper 486、ticks 16930）。
- 内容：物品 19→23（4 本秘籍）；地图 2→7；黑风林敌人调整为 15（14 普通 + 首领），降低密度以适配 1 级角色。
- 验收 bot 更新：先向村长讨《引气诀》并研习，再走新地图路线；首领战可胜（1 次死亡、约 16930 tick 完成）。
- 石灯渡静室坐标改为 (33,22)（老槐树下），黑风林灵脉改为 (50,30)。

### 兼容性
- `save_schema` 3 新增字段均 `#[serde(default)]`；v0.2.0 旧档可反序列化但无功法；内容 digest 变化后读档校验会拒绝旧档。
- 未提供 Web/macOS；Linux 桌面图形环境未实机验证；外部 CC0 素材仅核实未导入。

## [0.2.0] — M3 修炼与突破（2026-12-19）

### 新增
- **dhx-model**：`Realm::Stage`（凡人/炼气一至九层/筑基..化神 前中后圆满/飞升）与 `next_breakthrough` 阶梯代数；`cultivation.rs`（`Cultivation` 修为/寿元/年龄账本、`BreakthroughRecord`、`AdvanceBlock`、`SpiritVein`、`CultivationPlace`）。
- **命令/事件**：`Command::Breakthrough`、`Command::AdvanceWorld { days }`；事件 `RealmAdvanced`、`BreakthroughFailed`、`RetreatFinished`、`LifespanWarning`。
- **dhx-content**：`data/cultivation.toml`（规则：打坐速率、静室倍率、冲关基础成功率、悟性/灵根/气运加成、失败惩罚、冲关耗时、各阶段阈值、寿元表、静室与灵脉位置）；registry 读取并校验；`items.toml` 新增 `item.spirit_stone`（下品灵石）。
- **dhx-sim**：`cultivation.rs` 系统——打坐实时修炼（`sys_cultivate`，每 tick 按 Q=B×灵根×悟性×环境 累加修为）、小境界自动精进、大境界冲关（`try_breakthrough`，确定性随机、成功/失败结算、耗日、失败损失修为 50%/寿元 2 年/气血 20%）、闭关批量推进（`retreat`，按日结算修为并推进世界时间与年龄，遇「可冲关/寿元尽/身死」提前结束）、寿元耗尽坐化；`PlayerData` 新增 `cultivation`、`spirit_stones`、`cultivation_frac` 等字段；`CultivationLog` 资源。
- **dhx-save**：`save_schema` 2（`PlayerSave.cultivation`、`spirit_stones`，旧字段 `#[serde(default)]` 兼容反序列化）；新增 `SaveStore::load_with_digest(slot, Option<&str>)`，dhx-godot 读档时校验内容 digest（不匹配返回 `content_digest_mismatch`）。
- **dhx-godot**：桥接版本 0.2.0；`GameSession` 暴露 `cultivate` 相关命令（`{"type":"breakthrough"}`、`{"type":"advance_world","days":N}`）与视图 `player.cultivation`、`player.spirit_stones`。
- **Godot UI**：`C` 键修炼面板（修为条/境界/寿元/环境/速度/灵石、打坐开关、闭关 1/7/30/90 日、冲关按钮与成功率/材料/阻塞原因）；HUD 状态行显示「修为 炼气3层 45.2%」与「可冲关(C)」；`game.gd` 监听新事件（realm_advanced/breakthrough_failed/retreat_finished/lifespan_warning）。
- **测试**：`crates/dhx-sim/tests/cultivation.rs` 8 项（初始状态、打坐自动精进、冲关前置校验、闭关推进时间与修为、闭关在可冲关时提前结束、冲关成功与耗日/寿元、存档往返、寿元耗尽仅触发一次）；实机 E2E 增加 C 面板 → 闭关 90 日 → 炼气九层圆满 → 冲关 → 筑基前期（25 张截图）。
- **发行**：v0.2.0 Windows/Linux 安装包与 tar.gz；`docs/RELEASE_NOTES_v0.2.0.md`。

### 变更 / 修复
- 回放夹具 `fixtures/m1.replay.json` 更新为 M3 内容与新哈希 `16b48ab9…851be0`。
- 修复 v0.1.0 的 `module` 若干历史遗留：`SaveStore::load` 不再返回未使用的 `ContentDigestMismatch`（桥接层用 `load_with_digest` 实际校验）。
- 版本号统一升至 0.2.0（Cargo.toml、dhx-godot BRIDGE_VERSION、安装器、导出预设）。

### 兼容性
- v0.1.0 存档/回放（旧内容 digest）不可读，需开新档；无 schema 迁移代码。
- 未提供 Web（Wasm）与 macOS 包；Linux 桌面图形环境未实机验证。
## [0.1.0] — M1 首个可玩垂直切片（2026-12-19，已发布 v0.1.0）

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