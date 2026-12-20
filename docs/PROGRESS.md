# 开发进度（PROGRESS）

## 0.9.0 · 宗门风云

世界按整日独立结算，8 位村民与 2 个值守席位入册，新增青玄剑宗、百草灵谷和招新窗口。深度审查修复递补弟子入错山门、空席冻结战事，并补上战后败方折损境界最低门人；战殁同步退出村账与值守。跨区迁居：拜师者迁入山门并冻结石灯渡村账，读档一致；新增外门→内门→真传→长老晋升、大额捐药/学功减免及玩家宗门战兵力。Rust 134、桥接 36、界面 66；实窗结果见 TEST_REPORT。下一阶段完善实时战场伤亡及多宗外交。


## 0.8.0 · 雾汀问道　2026-12-20

M5 与 M6 部分实现。村民生计、采集再生、七门功法、两处分院及散修路线已接入 Rust 模拟、桥接和界面。战斗胜负经原掉落、因果与死亡系统结算。村庄和分院在远离玩家时仍按时结算。新增建筑和角色图集，行囊中功法有独立滚动区。

现阶段角色仍走预置路线，两处分院的修行按库存与累计人日结算，尚无完整弟子成长、迁徙、宗门战争或飞升。下一阶段优先让生计计划驱动目的地，并让门派弟子有独立的境界、去向和递补来源。测试与产物见 [测试报告](TEST_REPORT.md) 和 [本地发行](RELEASE.md)。

Rust 120、桥接 36、界面 61、实窗 86 项通过。两个平台已生成本地安装包，导出程序无头自检与三份文件的 SHA-256 校验通过。

## 历史记录

> 观测时点：2026-12-19 23:51（Asia/Shanghai）。**当前版本 0.7.0「功法熟练度」**，基于前序未提交迭代继续，未丢弃既有改动。

## 1. 状态总览

- **当前版本**：0.7.0；主题为设计书 §3.3 功法熟练度五档成长、被动缩放与匹配神通耗蓝减免。
- **已完成并验证**：M1 闭环、M3 修炼、M4 世界/功法、M2 八式神通/连携（v0.4）、主修被动/火狐残傀（v0.5）、石灯渡工坊5配方（v0.6）、功法五档熟练度（v0.7）。
- **内容**：8技能、28物品、6敌人、1悬赏、7地图、4功法、5配方；`save_schema=3` 未变，新增 `technique_proficiency` serde default；内容digest变化仍拒绝旧档无迁移。
- **夹具**：`state_hash=0d6c33b34304f8d3d2f8eec9a63fcd5814cfd560178d0a3f1404d93685ac049d`；digest `9a09f3a5f252b7bcd1631649090cdc3fa7f9768c348ba3370bdb4787921dacf0`；ticks17283、karma30、copper493、picked24/equipped7/kills16/deaths1、reload_verified=true。
- **Git**：未提交/推送/上传；`.idea/` 外部未跟踪未触碰。

## 2. 本轮完成

1. **配置/校验**：`ProficiencyRules` 在 `techniques.toml [proficiency]`：门槛 `[0,60,180,420,840]`、被动倍率 `[10000,11000,12000,13000,15000]`、减免 `[0,1,2,3,4]`、打坐+1/匹配施法+2；registry校验递增/范围/不下降/获取量。
2. **纯规则**：`rules.rs` 增档位、进度、缩放、匹配、减免、实际耗蓝纯函数与1项单测；整数基点舍入。
3. **权威积累**：`sys_meditate` 每满60 tick给当前主修+1；`resolve_cast` 匹配主动神通成功结算+2；仅有效主修增长；跨档重算并 `TechniqueMasteryUp`；化境封顶。
4. **消耗与战斗**：`start_cast` 实际扣减免后灵力；`damage_enemy`/治疗/护盾使用缩放后被动；`SkillView.mana_cost` 为实际耗蓝；`TechniqueView` 增熟练度字段与缩放摘要。
5. **存档**：`PlayerSave/PlayerData.technique_proficiency:BTreeMap<String,u64>`；读档过滤未习得/未知ID并封顶；旧JSON缺省空表。
6. **界面**：行囊已习得卡片 `TechniqueMastery_<id>` 显示档位/进度/倍率/减免；HUD自动显示实际耗蓝；`game.mastery_log`；行囊列最小高度收紧，已学一行h682≤700，压力h666。
7. **测试/版本**：新增 `mastery.rs` 5项；smoke/ui_smoke扩展；版本统一0.7.0；夹具重生成。

## 3. 当次验证

| 检查 | 结果 |
|---|---|
| `scripts/check.ps1` | exit0 `ALL CHECKS PASSED`（`artifacts/v070_check.log`） |
| `cargo test --workspace --locked` | **103 passed / 0 failed / 0 ignored**（前序97 + mastery 5 + rules 1） |
| `dhx validate` | 8/28/6/1/7/5；digest `9a09f3a5…acf0` |
| `dhx simulate --seed 2026` | 真实报告 `.staging/v070-sim-report.json`；闭环/reload_verified=true；ticks17283/karma30/copper493/picked24/equipped7/kills16/deaths1 |
| Godot `smoke.gd` | **28 PASS / 0 failed**（版本0.7.0、初始入门熟练字段） |
| Godot `ui_smoke.gd` | **50 PASS / 0 failed**（熟练度行内容、已学一行h682、24条压力h666、滚动区178） |
| 窗口 `e2e_play.gd` | 结果见 [TEST_REPORT.md](TEST_REPORT.md)；主线回归，不含长时打坐升档专项 |
| 本地发行包 | 见 [RELEASE.md](RELEASE.md)（未上传） |

## 4. 已知限制

- 熟练度只统一缩放被动+减免耗蓝，无每门专属分支/技能树/新段数/主动技；数值首轮初值未经大样本平衡。
- 普攻/遁术/被拒绝施法不积累；无训练NPC、丹药加速或离线熟练度。
- 熟练度界面绑定与720p布局由无头真实节点+合成视图验证；窗口E2E未做真实长时打坐升档/人工目视手感。
- 工坊仍5固定配方100%成功；Linux桌面图形/Web/macOS未验证；无性能基准/审计工具；无旧档迁移。

## 5. 下一步

1. 人工试玩各档成长节奏并校准门槛/倍率/减免；补窗口专项E2E验证升档提示与技能栏耗蓝变化。
2. 后续可做每门功法专属分支/主动技、修炼丹药加成，或工坊失败产物/批量队列/动态市场。
3. 获用户明确授权后才提交/推送/公开发布。
