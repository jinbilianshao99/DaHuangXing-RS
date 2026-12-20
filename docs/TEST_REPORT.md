# 测试报告（TEST REPORT）
## 0.8.0 雾汀问道 · 2026-12-20

Windows x86_64，Godot 4.7.2，Linux 构建使用 WSL Ubuntu 24.04。下表仅列最终复测。日志在本机 artifacts 目录，截图在 artifacts/screenshots。

| 检查 | 实测 |
|---|---|
| cargo fmt --all -- --check | 通过 |
| cargo check --workspace --all-targets --locked | 通过 |
| cargo clippy --workspace --all-targets --locked -- -D warnings | 通过 |
| cargo test --workspace --locked | 120 项通过，0 失败。含 17 项修炼相关测试与 8 项村庄回归，见 lftest.log |
| cargo build --workspace --release --locked | Windows 成功，见 lfwin.log |
| cargo build -p dhx-godot --release --locked --offline | WSL 成功，见 lflinux.log |
| python scripts/gen_maps.py 与 dhx validate --data data | 已重建并校验可达性，8 图、31 物品、8 敌人定义，Godot 数据副本逐字节相同 |
| dhx replay --file fixtures/m1.replay.json --verify-hash | 17283 tick，功德 30，铜钱 493，状态摘要及三项数值一致，见 lfreplay.log |
| Godot --headless --path godot --script res://tests/smoke.gd | 36 项通过，0 失败。含 0.7.0 实际清单与存档校验、载入、另槽迁移、重载，见 migration08.log |
| Godot --headless --path godot --script res://tests/ui_smoke.gd | 61 项通过，0 失败。功法滚动区、观人札记、两派与遗刻、休整跨日，行功面板高 652 像素，见 lfui.log |
| Godot --path godot --fixed-fps 60 --disable-vsync --script res://tests/e2e_play.gd | Windows 1280×720 实窗，86 项通过，0 失败，37 张截图。请客、狼王、谷内采集、换修冲关、访碑、拜入百草灵谷、捐药授卷、存读档，见 lfe2e.log |

实战夺卷由 Rust 集成测试驱动普通攻击、死亡、掉落和拾取，检查 30 业障与重载不复活。独行路线测试两阶段拓印与重复领取拒绝。窗口测试走拜师路线。回归曾发现七张功法卡撑高行囊、行功面板超出 700 像素预算，已分别增加独立滚动区域、缩小面板间距。内容换行统一 LF 后重新生成固定种子期望值并重跑全部测试。未进行 Linux 桌面图形实测、长期平衡压测或完整飞升流程。

## 发行验证

- scripts/build_release.ps1 -SkipLinuxBuild 使用本轮已编译并复制的 WSL 动态库。窗口占用 DLL 时复制曾失败，关闭测试窗口后重跑成功。两个导出程序均输出 DHX_SELFTEST_OK，检查素材加载入口、创建角色、村账、分院和存读档。两端导出动态库与各自构建产物的 SHA-256 相同。
- WSL 中 sha256sum -c SHA256SUMS.txt 三项通过。首次安装测试的 HOME 被外层 shell 提前展开，生成的 game 目录和桌面项已移到测试临时目录并核实原路径不存在。改用显式临时路径复测 Linux 安装器，安装及再次独立执行自检均成功，见 isolated-install08.log。未实际安装 Windows NSIS 包，避免改动当前用户注册表和快捷方式。
- 未执行 cargo audit、cargo deny 或 Miri。本轮未新增依赖或 unsafe 代码。测试结果仅对应当前迭代。

## 旧版结果归档

> 观测时点：2026-12-19 23:53（Asia/Shanghai，Windows x86_64，rustc 1.100.1，Godot 4.7.2-stable，RTX 3060 / OpenGL 3.3）。以下为 **v0.7.0「功法熟练度」当次真实结果**；历史版本结果不再作为当前证据。

## 1. 总览

| 检查 | 当次实际结果 |
|---|---|
| `scripts/check.ps1` | **退出码0，`ALL CHECKS PASSED`**（`artifacts/v070_check.log`）：fmt/check/clippy `-D warnings`/release/test/数据同步/release扩展/Godot import+smoke |
| `cargo test --workspace --locked` | **103 passed / 0 failed / 0 ignored** |
| `dhx validate --data data` | exit0：skills8、items28、enemies6、quests1、maps7、recipes5；digest `9a09f3a5f252b7bcd1631649090cdc3fa7f9768c348ba3370bdb4787921dacf0` |
| `dhx simulate --seed 2026` | 真实报告 `.staging/v070-sim-report.json`；`completed/boss_defeated/quest_claimed/reload_verified=true`；ticks17283、karma30、copper493、picked24/equipped7/kills16/deaths1；`state_hash=0d6c33b34304f8d3d2f8eec9a63fcd5814cfd560178d0a3f1404d93685ac049d`；夹具已回填，CLI 9项通过 |
| Godot `smoke.gd` | **28 PASS / 0 failed**（`artifacts/v070_smoke.log`）：桥接0.7.0、初始入门熟练字段（0/入门/下一档60/倍率10000）、recipes5/items28与既有路径 |
| Godot `ui_smoke.gd` | **50 PASS / 0 failed**（`artifacts/v070_ui_smoke.log`）：已习得功法显示 `小成 60/180`、`被动×110%`、`匹配耗蓝-1`；已学一行面板h682≤700；24条物品压力h666、列表2562px在178px视窗滚动；工坊面板h471 |
| 窗口 `e2e_play.gd` | **77 PASS / 0 FAIL / 33张截图 / exit0**（`artifacts/e2e_v070.log`，`attempt 1 quest=completed hp=309 tick=8986`，`e2e fight frames=914`）；既有主线战斗、连携、冲关、存读档回归。**不包含长时间打坐升档/工坊专项路线** |
| 本地安装包 | 见 [RELEASE.md](RELEASE.md)（未上传） |

## 2. Rust 分类（103）

dhx-model22、dhx-content4、dhx-save6、dhx-sim库**12**、acceptance1、combat_builds7、combat_m2 7、cultivation9、gameplay7、mastery**5**、production8、world_m4 6、dhx-cli9 = 103。

### 2.1 `crates/dhx-sim/tests/mastery.rs`（5/5）

全部经公开 `Game::{new,submit,step,advance,view,snapshot,from_save,registry}`、`Command`、`SaveData` 驱动。

1. `fresh_character_starts_at_entry_rank_with_base_passive_and_cost`：新角色四功法均0点/入门/下一档60/进度0/倍率10000/减免0；引气诀摘要基础+20；青元12、火球18；灵力上限156。
2. `meditation_and_matching_cast_build_mastery_and_unlock_discount_and_scaling`：引气诀主修打坐3601 tick（含60个满秒）得60点，仅一次升档事件→小成；被动+20→+22，灵力上限176→178；所有神通耗蓝-1（青元12→11、火球18→17、普攻仍0）；实际施放青元后灵力按11扣除；成功结算+2→62点。
3. `great_achievement_scales_passive_healing_and_matching_cost_only`：长春功180点大成：被动×120%，摘要 `气血上限+48 · 木系直接伤害+12% · 回春治疗+36%`；相对入门上限+8；木系青元12→10、回春22→20；火球18/灵盾15/庚金16/遁术10不变。实战同起点hp100/mp30：入门耗蓝22、大成耗蓝20；入门治疗154，大成162（+30%→+36%的加成差，非将总治疗乘1.2）。
4. `only_matching_element_casts_grant_mastery`：主修长春功施放火球成功但熟练仍0；施放木系青元后+2；未习得/非主修引气诀不增长。
5. `mastery_caps_at_perfection_switching_keeps_each_and_reload_persists`：引气诀839→840升化境，被动+30、上限186、全神通减免4（火球18→14、遁术10→6）；到顶继续打坐不再涨不发档位事件。切换长春功保留引气840，长春从59点继续下一满秒到60升小成，上限340→344，引气仍840。快照读档保留两门进度与派生属性。读档过滤未知 `tech.ghost`；旧JSON移除 `technique_proficiency` 字段按空表反序列化可读。

### 2.2 纯规则单测

`rules::tests::mastery_ranks_progress_scaling_and_cost_discount_are_deterministic`：验证门槛边界0/59/60/179/180/419/420/839/840/9999、进度基点、封顶840、`scaled_combat` 对全部7个字段的110%/150%舍入结果、耗蓝最低0。全库单测12项。

## 3. 发现并修复的问题

- 首版 `mastery.rs` 对打坐积累窗口少1 tick（从tick0开始推进3600步只覆盖到3599，满秒59次），测试如实得59点；调整推进边界后60点升档，产品规则未改。
- 治疗缩放测试初版误将总治疗预期提高20%；实际配置语义为治疗加成由+30%升至+36%，同一局面154→162，已按真实规则更正断言与文档措辞。
- 新增熟练度行后行囊面板高702px超过700预算；将左右滚动视窗最小高230→210、190→170，实测已学一行h682、压力h666、滚动178px。
- `mastery.rs` 测试辅助函数多余显式生命周期被 `clippy -D warnings` 拒绝，已移除并重跑。
- 一次门禁与窗口E2E并行时Godot持有 `dhx_godot.dll`，扩展复制报文件占用；E2E退出后重跑门禁通过。最终结果来自重跑日志，不把被占用那次当作通过。

## 4. 未覆盖/限制

- 熟练度界面用合成已学视图验证文字和720p布局，真实权威数值/事件由Rust测试覆盖；窗口E2E仍是旧主线，未真实长时间打坐看升档提示/技能栏实际变化，未人工目视手感。
- 熟练度仅统一倍率缩放与耗蓝减免；无每门专属分支/新段数/主动技/训练NPC/丹药加速/离线成长；数值首轮初值未做大样本平衡。
- 工坊仍5固定配方100%成功；Linux桌面图形/Web/macOS未验证；无性能基准/审计工具；无旧档迁移。
