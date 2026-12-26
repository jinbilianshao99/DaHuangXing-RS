# 会话交接（HANDOFF）

## 0.10.0 · 宗门往来（战后议盟与定向出使）· 2026-12-26

议盟规则在 `crates/dhx-sim/src/society/diplomacy.rs`，由 `society.rs` 在停战归零后的次日消费 `talks_due`。UI 入口在 `godot/scripts/panels.gd` 的 `open_diplomacy`。用 `cargo test --locked -p dhx-sim --test society_regressions -- --nocapture` 重跑 22 项专项测试和 360 日统计。完整验证见 TEST_REPORT。Windows 和 Linux 扩展已同步，本地试玩产物在 `dist/diplomacy-1226/`。下一步可让使者从山门出发、途中到访和按期返回，继续保证同一人同一时刻只在一地出现。

发版：版本统一升至 **0.10.0「宗门往来」**；`scripts/check.ps1` exit 0，Rust 148、桥接冒烟 36、UI 110、窗口 E2E 101 PASS / 0 FAIL / 42 截图；v0.10.0 三份产物见 [RELEASE.md](RELEASE.md)（Windows 33,977,001 字节、Linux 安装器 35,901,676 字节、tar.gz 35,897,240 字节），WSL 隔离目录安装→自检→再次自检→卸载通过；回放夹具 hash `c3e0777b…7711`。

## 差事出勤与使者 · 2026-12-20

入口：`crates/dhx-model/src/save.rs` 的 `Duty` 与 `Society.duties`、`crates/dhx-sim/src/society.rs` 的 `assign`/`next_day`、`crates/dhx-sim/src/spawn.rs` 的 `spawn_duty`（点位常量 `HALL_POSTS/GATE_POSTS/STORE_POSTS/COURT_POSTS/GUEST_POSTS`）、`crates/dhx-sim/tests/society_regressions.rs`。接手时修复了 `sect.rs` 义诊溢出对 `VecDeque` 误用 `.push` 的编译错误。山门门人现按当日差事出勤，出使者在对盟山门作客。验证：`scripts/check.ps1` exit 0；`cargo test` 144/0；UI 92/0；窗口 E2E 98 PASS / 0 FAIL / 41 截图；v0.9.0 发行包已重建，Windows/Linux 导出版自检与 WSL `/tmp/dhx-v092-final` 安装→再次自检→卸载通过（digest `f4df3f18…d68d`，夹具 hash `99668b0c…2b09`）。下一步：让同盟按关系重组、让门人差事驱动实际跨图行程，或补出使者的窗口专项 E2E。

## 四宗外交 · 2026-12-20

从 crates/dhx-sim/src/society.rs 的 next_day、crates/dhx-model/src/save.rs 的 Society 与 godot/scripts/panels.gd 的 open_society 继续。用 cargo test --locked -p dhx-sim --test society_regressions 验证。下一步可将门人当日差事与地图行程同步，并让同盟根据关系重组。现有差事是按日结算，地图轮值仍沿用原规则。


## 四宗联调复测 · 2026-12-20

已分离山门入口与接引弟子，四宗独立收徒、按贡献分配灵脉，迁居者在山门轮值。此前导航阻塞已解除。Rust 工作区 136 项通过，Clippy 通过，Windows 实机 E2E 0 失败、41 张截图，四宗均完成往返。Linux 桥接库已构建，未复测 Linux 实机。详见本机 .staging/itertest 与 .staging/itere2e。以下为历史记录。


## 0.9.0 · 扩图与四宗（最新）

入口为 `scripts/gen_maps.py` 生成的 `data/maps.toml` 与 `godot/data/maps.toml`、`crates/dhx-sim/src/society.rs`、`sect.rs`、`crates/dhx-sim/tests/society_regressions.rs`、`godot/scripts/panels.gd`、`world_view.gd`。雾汀谷 56×40，四座山门各 44×32；宗门分两同盟；新增两门传承与五张 CC0 怪物序列帧。内容与迁移白名单已更新。

**当前阻塞**：窗口 E2E 7 项导航/资源时序失败（遗刻/山门绕行、闭关资源准备）；产品与内容门禁通过，`e2e_play.gd` 需按 BFS 可达路径与资源准备更新。

**最近验证**：`scripts/check.ps1` exit0 `ALL CHECKS PASSED`；`cargo test --workspace --locked` 134/0；Godot smoke 36、UI 66；E2E 60/7/30截图。内容 digest `38b765fd6944bb90b7a86bf386534b9f636ba1a257f3a36309e7a2a94313dbe9`，fixture hash `ece2692899e6484fd265c2af9a102538683b15826787ac5cdfaf72e7b19b850b`。

**下一阶段**：更新 E2E 路径后重跑；重建发行包并复核；继续实时战场伤亡或多宗外交。

## 0.9.0 · 宗门风云

入口为 dhx-sim/src/society.rs、cultivation.rs 的跨日推进、spawn.rs 的值守轮换和 panels.gd 的 open_society。运行 cargo test -p dhx-sim --locked 及 Godot tests/ui_smoke.gd。当前宗门战采用三日结算，战后败方折损境界最低门人；递补游修回到自己空缺的分院，空缺席位不会冻结已开战事。下一步可将门派出勤接入跨地图日程。


## 0.8.0 · 雾汀问道　2026-12-20

入口为 crates/dhx-sim/src 的 village.rs、sect.rs、cultivation.rs，及 godot/scripts 下的 game.gd、panels.gd、world_view.gd。分院和遗刻使用带稳定 ID 的地点，读档避免重生已死亡传功者。新功法在 data/techniques.toml，地图须经 scripts/gen_maps.py 生成。内容摘要按字节计算，.gitattributes 已固定 TOML 为 LF。正文基于当前 Rust 设计稿及用户描述，未定位到 C++ 版源码。

先检查 git status --short，保留已有工作区修改。执行 scripts/check.ps1，然后按 [测试计划](TEST_PLAN.md) 运行窗口验收。变更数据务必重新评估迁移白名单和固定种子回放。后续应优先补分院日常 NPC、动态目的地和上阶入门任务。当前限制和实测数据见 [测试报告](TEST_REPORT.md)。

窗口流程采集 37 张截图，最新结果为 86 项通过。旧版实档回归使用 fixtures/v070.manifest.json 和 v070.world.json，保持原始字节。两个平台均已打包，发布标签为 v0.8.0。

## 历史记录

> 2026-12-19 23:51 Asia/Shanghai。项目 `E:\Code\rust\DaHuangXing-RS`，**v0.7.0「功法熟练度」已实现并通过当次自动化验证**；未提交/推送/上传；`.idea/` 外部未跟踪未触碰。勿 reset/checkout 覆盖前序未提交迭代。

## 1. 当前能力

M1闭环、M3修炼、M4世界/功法、M2八式神通/五行连携（v0.4）、四门主修战斗被动/火狐残傀（v0.5）、石灯渡工坊炼丹炼器5配方（v0.6）、**四门功法独立五档熟练度（v0.7）**。Rust权威模拟+Godot4纯视图，固定60Hz/14系统顺序，内容8 TOML。

## 2. v0.7.0 实现索引

- **数据/校验**：`dhx-content/src/types.rs` `ProficiencyRules{thresholds[5],passive_bp[5],cost_discount[5],meditation_gain,cast_gain}` 与 `TechniqueFile.proficiency`；`data/techniques.toml [proficiency]` 默认门槛 `[0,60,180,420,840]`、倍率 `[10000,11000,12000,13000,15000]`、减免 `[0,1,2,3,4]`、+1/+2；`registry.rs` 校验并 `ContentRegistry::proficiency()`。
- **规则**：`rules.rs::{mastery_rank,mastery_progress_bp,scaled_combat,active_scaled_combat,technique_matches_element,mastery_cost_discount_for,effective_mana_cost}`。仅缩放主修战斗被动；通用引气诀匹配任意元素主动神通并减免所有神通耗蓝；限定元素功法只匹配/减免同系；整数基点四舍五入。
- **积累/消耗**：`systems.rs::grant_technique_proficiency` 只给当前有效主修加点、封顶840、跨档重算并 `TechniqueMasteryUp`；`sys_meditate` 每满60 tick +1（血蓝满也加）；`resolve_cast` 主动神通成功结算后匹配元素+2（被拒绝施法不到此处）；`start_cast` 实际扣除减免后耗蓝；`damage_enemy`/治疗/护盾使用缩放被动；`recompute_player_stats` 与 `from_save` 用缩放被动。普攻/无元素/被拒施法不积累。
- **存档/视图/事件**：`PlayerSave/PlayerData.technique_proficiency:BTreeMap<String,u64>` serde default；读档过滤未习得/未知ID并封顶；`TechniqueView` 增 `proficiency/mastery_rank/mastery_label/mastery_next_threshold/mastery_progress_bp/mastery_bonus_bp/mastery_cost_discount`，`combat_summary`为当前档位缩放值；`SkillView.mana_cost`为实际值；`EventKind::TechniqueMasteryUp{technique,name,rank,label}`；桥接0.7.0，无新方法/命令。
- **UI**：`panels.gd` 已习得功法卡片 `TechniqueMastery_<id>` 显示档位/进度/倍率/减免；为720p将左装备视窗最小高230→210、右行囊滚动190→170；实测已学一行h682、24条压力h666、滚动178。`game.gd` `mastery_log` 记录升档；HUD技能槽自动读实际耗蓝。
- **版本/发行**：Cargo/lock、桥接、导出、NSIS(BOM EF BB BF)、Linux header、package_release.py、安装器README/NOTICES均0.7.0。

## 3. 当次验证

- `scripts/check.ps1`：exit0 `ALL CHECKS PASSED`（`artifacts/v070_check.log`；曾因mastery测试函数多余生命周期被clippy拒绝，已修复重跑）。
- `cargo test --workspace --locked`：**103 passed/0 failed/0 ignored**（前序97 + mastery5 + rules1）。
- `dhx validate`：8技能/28物品/6敌/1任务/7地图/5配方；digest `9a09f3a5f252b7bcd1631649090cdc3fa7f9768c348ba3370bdb4787921dacf0`。
- `dhx simulate --seed 2026`：真实报告 `.staging/v070-sim-report.json`；ticks17283/karma30/copper493/picked24/equipped7/kills16/deaths1；completed/reload_verified=true；state_hash `0d6c33b34304f8d3d2f8eec9a63fcd5814cfd560178d0a3f1404d93685ac049d`；夹具已回填，CLI9项通过。
- Godot `smoke.gd` **28 PASS/0 failed**（`artifacts/v070_smoke.log`）；`ui_smoke.gd` **50 PASS/0 failed**（`artifacts/v070_ui_smoke.log`，熟练度行与布局）。
- 窗口 `e2e_play.gd`：最终见 [TEST_REPORT.md](TEST_REPORT.md)；只回归既有主线，不含长时间打坐升档专项。
- 本地安装包：见 [RELEASE.md](RELEASE.md)（未上传）。

## 4. 限制/未验证

- 熟练度只统一缩放被动+减免耗蓝，无每门专属分支/技能树/新段数/主动技；数值首轮初值未经大样本平衡。
- 熟练度UI绑定用合成视图验证；未真实窗口长时打坐观察升档提示/技能栏变化，未人工目视手感。
- 工坊仍5固定配方100%成功；Linux桌面图形/Web/macOS未验证；无性能基准/审计工具；无旧档迁移。

## 5. 下一步

人工试玩成长节奏并校准；补真实窗口升档专项E2E；后续可做专属功法分支/主动技、修炼丹药或生产失败产物/批量/市场。新素材先核实原始许可；获授权后才提交推送发布。

## 6. 恢复命令

```powershell
cd E:\Code\rust\DaHuangXing-RS
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\check.ps1
cargo test -p dhx-sim --test mastery --locked -- --nocapture
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd
.\tools\godot\Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd
```
