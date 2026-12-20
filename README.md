# 凡人问仙录·大荒行（DaHuangXing-RS）

> 2D 俯视角即时战斗与沙盒修仙，单机离线。当前源码 **0.9.0「宗门风云」**。村民按时买饭做工，两个门派各自收药修行。玩家可以拜师、夺卷或独自参悟遗刻。
> 设计总纲见 [DaHuangXing-RS-Design-v2.0.md](DaHuangXing-RS-Design-v2.0.md)；实现事实、测试证据与已知限制见 [docs/](docs/)。

## 软件简介

玩家在原创东方玄幻世界「大荒」中从凡人起步，可走修炼突破、除魔悬赏、采集炼药、结交 NPC、探索村落与密林等路线。首个可玩闭环（M1）为：

**创建人物 → 石灯渡悬赏板接榜 → 过桥进入黑风林 → 实时战斗、拾取并穿戴装备 → 击败首领「黑风狼王」获 30 功德 → 返回悬赏板领奖 → 三槽存档 → 重开读档恢复。**

权威游戏逻辑全部在 Rust（`dhx-sim`，60Hz 固定 tick、确定性随机、bevy_ecs 独立使用）；Godot 4.7.2 只做输入采样、渲染与 UI。客户端不自行计算伤害、冷却或五行连携。

## 宗门风云

- 按 **N → 宗门风云**，随时查看下次招新、修士名册、灵脉归属和大事记。在雾汀谷两桥北岸按 **G** 上山。青玄剑宗有剑坪和灵晶，百草灵谷有双桥药圃。闭门期间仍可到藏经阁交药、学功和辞门。
- 年满十二岁的村民从渡口抄卷入道，炼气后在开山日择师，积三日门贡换取本门功法。宗门每天轮流供一人用药，功法限制突破上限。寿尽的村民退出地图与村账活动，山中值守空缺另有新一代游修补位；递补者会回到自己空缺的分院值守，不会误投另一宗门。
- 两宗药库紧张时争端加快，达 12 后开战三日。军需耗药，门人境界和库存影响胜负。胜方占据雾汀灵脉，每日多收一株灵草；**败方会折损一名门人**（境界最低者，同境界按修为进度与稳定 ID 决胜），战殁者写入大事记、退出村账与值守，战报上限仍为 24 条。战争逐日结算，即使一方暂时无人值守也会倒计时并产生胜者；兵源未齐时不会升级新争端。
- **跨区迁居**：村民拜师后迁入对应山门，石灯渡村账冻结其收支与活动，地图实体与行程缓存同步移除；读档按 `home_map/relocated` 恢复，已迁居者不会回到石灯渡。战殁/寿尽者清空 `home_map` 并退出宗门。村民迁居后不再出现在石灯渡地图、村账活动名单或请客列表。
- **职级晋升**：本门弟子可晋升 外门→内门→真传→长老，门槛分别为 15/45/90 点门贡，并要求炼气/筑基/结丹。晋升扣门贡、写入 `member_rank` 与 `SectRankUp` 事件；退出师门清空职级。职级还解锁大额捐药（3/6/9/12株）与请授功法减免（3/2/1/1门贡），玩家境界与职级会作为本宗兵力参与宗门战。观人札记与宗门面板显示当前职级。游戏运行中的自然时间、休整、闭关和冲关都能推进世界，退出游戏期间不计时。

## 核心功能

### 雾汀谷行路指南

1. 在石灯渡广场向北走到牌坊，按 G 进谷。南岸有三丛灵草和东滩灵晶。灵草通常六小时再生，灵晶需一日。C 可安全休整一日，寿元照走，村账、分院与草木一起结算。
2. 主修《引气诀》后在溪心洗髓台按 C。每个实际闭关日消耗一株灵草，或用一枚回气丹换三倍日收益。回气丹也能在战斗中回蓝。药铺丹炉用两株灵草和十铜可炼一枚。进阶受功法倍率、灵根、悟性和场地影响。
3. 引气诀至炼气九层。长春功、焚天诀、金刚诀至筑基圆满。剑河真解、百露丹经、归墟道卷分别至结丹、元婴、化神圆满。到顶须改修，换回低于自身境界的功法也无法继续炼化。每次实际冲关耗一枚下品灵石和十四日，失败也会消耗。
4. 北岸西边为青玄剑宗，东边为百草灵谷。每六天的头两天开山，炼气后可在这两天找接引弟子加入，交三株灵草得三门贡，再请授功法。辞门会清空门贡，保留所学。外人也可确认袭击，分院永久敌对，击杀驻守弟子增加 30 业障，落地秘籍要拾取。
5. 散修可到北岸正中寻遗刻。炼气后用五枚灵石追摹剑河真解，结丹后用三枚灵石拓印归墟道卷。三条路线都需按 I 研习并设为主修。不必先打狼王。


- **建角**：姓名（1–16 字）、5 种出身（各带初始物品、属性修正与铜钱）、年龄 16–30、灵根（单/双/天灵根，五行亲和）、五项属性（基础 50 + 10 点可分配）、随机开局。
- **M2 即时战斗**：WASD 移动、鼠标瞄准、左键普攻、右键格挡、Q/E/R/F/T/V/X 八式神通；前摇、后摇、冷却、灵力消耗、暴击与格挡。
  - 八式神通覆盖金、木、水、火、土：普攻、青元剑气（木·弹道）、赤炎火球（火·范围+灼烧）、玄水寒潮（水·范围+寒滞减速）、庚金剑气（金·直线贯穿，遇墙即止）、回春诀（木·回复气血并驱散异常）、灵盾术（土·护盾，受土灵根亲和加成）、遁术（位移）。
  - **五行灵印**：元素伤害命中存活敌人后留下 5 秒灵印，HUD 敌人头顶显示「金/木/水/火/土」徽记。
  - **相生·共鸣**：旧灵印生新法（如木印遇火、金印遇水、水印遇木），本次伤害 ×1.20，并返还灵力 5 点（不超过上限）。
  - **相克·破招**：新法克旧灵印（如金破木印、水破火印、火破金印），本次伤害 ×1.15；若敌人正在前摇/冲锋且不是首领，则打断并使其失衡 0.8 秒。首领免疫打断，但仍承受破招增伤。
  - 连携后消耗旧灵印；同元素只刷新；两种可玩路线：木火相生回灵续航流、金木相克破招抢攻流（另可用玄水迟滞与回春诀提高容错）。
- **v0.7.0 功法熟练度**：每门已习得功法独立累计熟练点，五档门槛 `0/60/180/420/840`。主修打坐每满60 tick +1（血蓝已满也积累）；成功结算匹配元素的主动神通 +2（通用引气诀匹配任意元素神通，长春/焚天/金刚只匹配木/火/土；被拒绝的施法不加）。被动效果倍率 `100%/110%/120%/130%/150%`，例：引气诀灵力上限+20→+22/+24/+26/+30；长春功回春加成+30%→+33%/+36%/+39%/+45%。匹配神通耗蓝减免 `0/1/2/3/4` 点（不低于0；通用引气诀作用于全部神通，其余仅对应元素）。切修保留各功法熟练点，仅当前主修增长；跨档提高上限不免费补满当前血蓝。行囊功法卡显示熟练档位/进度/倍率/减免，HUD技能栏显示减免后的实际耗蓝。熟练点随存档保存，旧JSON缺字段按空表读取，未知或未习得ID在读档时忽略。
- **v0.6.0 石灯渡工坊**：药铺内丹炉（`cabinet.herb`，按 G）可炼金创药、回气丹、赤羽回元丹；铁匠铺锻炉（`anvil.forge`，按 G）可炼赤羽法衣、傀心玄甲。开工即托管并扣材料/铜钱，同一时间仅一个任务；工作期间可取消全额返还，完工自动入包，满包则暂存工位待领取。工坊面板显示配方、持有/需求、工期、进度与禁用原因。赤羽回元丹服后回复70气血与70灵力；赤羽法衣攻+3/防+5/血+15/灵+25；傀心玄甲防+12/血+50。存档保留托管任务，读档按剩余工期继续，不重复扣料/发奖。
- **v0.5.0 功法战斗被动**：只有已研习且当前主修的功法提供被动；换修后派生属性立即重算，不赠送回血或回灵。引气诀：灵力上限 +20；长春功：气血上限 +40、木系直接伤害 +10%、回春治疗 +30%；焚天诀：灵力上限 +10、攻击 +2、火系直接伤害 +20%；金刚诀：气血上限 +60、防御 +5、灵盾术护盾 +20%。无主修功法时不获得任何战斗加成；读档同样重算并忽略未研习的伪造主修 id。
- **v0.5.0 五行异兽与材料**：黑风林新增两只可选精英——北侧支路 `(52,18)` 的赤焰妖狐（火系远程，会留下灼烧，弱水；掉落火狐尾羽概率 70%），南侧乱石 `(46,41)` 的玄铁残傀（金系近战，防御 22、气血 220，惧火法；必掉玄铁傀心）。二者不在主线必经路上，不阻挡通往首领；新增材料火狐尾羽、玄铁傀心，可在行囊查看，暂无炼器配方。外形为原创程序化绘制，未引入新第三方素材。
- **敌人**：黑风狼（近战）、毒藤妖（远程·中毒）、影魅（潜行突袭）、赤焰妖狐（远程火法·灼烧）、玄铁残傀（高防近战）、黑风狼王（半血狂暴、震地预警圈、蓄力冲锋预警线、召唤狼群）。寒滞将敌人追击/走位移速降至 65%；黑风林 17 个敌人（16 普通 + 首领）。
- **掉落与装备**：14 件装备模板、3 种消耗品、7 种材料（含下品灵石）、7 本秘籍，共 31 种物品，30 格背包；穿脱实时更新派生属性；满包不销毁物品。5 条生产配方消耗材料与铜钱产出丹药/法衣/重甲。
- **悬赏与因果**：接榜（需在悬赏板前）→ 击败目标 → 领奖（幂等，需在板前）；功德/业障账本；死亡损失 10% 铜钱并回村半血复活。
- **修为与寿元**　Z 调息恢复气血灵力、温养熟练度。C 炼化灵草或回气丹才获得修为。老槐树下、洗髓台、黑风林古灵脉分别提供 1.5、2、2.5 倍收益。大境界需冲关，失败会损失修为、寿元与气血。
- **世界与传承**　7 门心法，10 张地图，8 位村民和 2 位驻守弟子。N 观人札记显示本地村民的打算、钱袋、饥饿、好感和近期收支。靠近饥饿的村民可以用 4 铜请客。
- **存档**：三槽；`manifest + generations + blake3` 校验；保留最近两代；最新代损坏自动回退上一代；拒绝覆盖损坏档。当前 `save_schema = 3`；内容 digest 变化会拒绝旧档，未实现跨版本迁移。
- **CLI**：`dhx validate / simulate / replay / inspect-save`；回放夹具 [fixtures/m1.replay.json](fixtures/m1.replay.json) 在 v0.5.0 重新生成并校验通过（hash `1b43ff3a…d42055`，karma 30、copper 493、ticks 17283）。
- **界面**：主菜单、建角、世界+HUD、行囊/装备与功法、悬赏、NPC 对话、修炼、存读档、暂停、结算，以及 M2 新增的 **道法图鉴（B）**；宣纸墨色 + 玉/古铜主题；底部八格技能栏显示五行徽记与冷却；剑气有瞬发剑虹，灵印有元素徽记，连携有扩散灵环、飘字与提示。危险预警用形状 + 文字 + 颜色，不依赖单一颜色。

## 系统要求

- **运行游戏**：Windows x86_64，支持 OpenGL 3.3（本机实测：NVIDIA RTX 3060，Godot 4.7.2-stable）。
- **构建 Rust**：Rust stable **1.100.1**（`rust-toolchain.toml` 固定，含 rustfmt/clippy），Edition 2024。首次构建需联网拉取 crates。
- **Godot**：**4.7.2-stable** Windows x86_64 便携版位于 `tools/godot/`（被 `.gitignore` 忽略）。GDExtension 以 API 4.7 编译，运行时须 ≥ 4.7。
- **未验证平台**：Linux 桌面图形实机、Web（Wasm）、macOS、移动端。

## 目录结构

```text
DaHuangXing-RS/
├── AGENTS.md / REQUIREMENTS.md / DaHuangXing-RS-Design-v2.0.md
├── Cargo.toml / Cargo.lock / rust-toolchain.toml / README.md / CHANGELOG.md
├── crates/
│   ├── dhx-model/    强类型 ID、定点几何、五行、命令/事件/视图/存档 DTO、DetRng
│   ├── dhx-content/  7 个 TOML 加载、交叉校验、地图可达性 BFS、blake3 digest
│   ├── dhx-sim/      权威模拟：Game 门面、固定串行系统、战斗/修炼/世界规则、视图、bot
│   ├── dhx-save/     三槽原子存档（manifest/generations/校验/回退）
│   ├── dhx-godot/    cdylib GDExtension 桥（GameSession，JSON 接口）
│   └── dhx-cli/      bin dhx：validate / simulate / replay / inspect-save
├── data/             内容定义：skills/items/enemies/quests/maps/cultivation/techniques.toml
├── fixtures/         m1.replay.json（验收回放夹具）
├── godot/            Godot 工程：scripts/*.gd、scenes/、extensions/、data/、tests/、assets/
├── docs/             DESIGN / ROADMAP / PROGRESS / HANDOFF / TEST_REPORT / DECISIONS / BRIDGE / ASSETS 等
├── scripts/          gen_maps.py、sync_data.ps1、build_extension.ps1、check.ps1、run_godot.ps1 等
├── artifacts/        实机 E2E 日志与截图（不入库）
└── tools/            godot/（便携版，不入库）
```

## 构建方法

```powershell
cd E:\Code\rust\DaHuangXing-RS

# 1) Rust 工作区（格式 / 检查 / 静态检查 / 测试 / 发布构建）
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked

# 2) 内容定义同步到 Godot 工程（data/*.toml → godot/data/）
.\scripts\sync_data.ps1

# 3) 构建并复制 GDExtension（-Release 用于正式运行/导出）
.\scripts\build_extension.ps1 -Release

# 4) 一键质量门禁（以上 Rust 门禁 + 同步 + 扩展 + Godot 导入与桥接冒烟）
.\scripts\check.ps1
```

首次在无 `.godot` 缓存的检出上运行 Godot 前先导入一次：`tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --import`。

## 运行与安装

```powershell
.\scripts\run_godot.ps1
# 或
.\tools\godot\Godot_v4.7.2-stable_win64.exe --path godot
```

- 当前源码为 **v0.9.0**。以下为上次发布的 v0.8.0 [下载 Windows / Linux 安装包](https://github.com/jinbilianshao99/DaHuangXing-RS/releases/tag/v0.8.0)。
- **v0.9.0 本地安装包**：状态、大小、SHA-256 与验证记录以 [docs/RELEASE.md](docs/RELEASE.md) 当次记录为准；`dist/release/` 同时保留历史包，`SHA256SUMS.txt` 只列当前版本。
- 安装/卸载说明、NSIS 静默安装参数与 Linux 自解压安装器用法见 [docs/RELEASE.md](docs/RELEASE.md)。

## 快速开始

1. 主菜单点「新游戏」→ 填写姓名、选出身与灵根、分配属性 → 「踏入大荒」。
2. 进村后可按 **B** 打开「道法图鉴」查看八式神通、相生相克表与连招示例。
3. 向上走到村中悬赏板按 **G** →「接取悬赏」→ Esc 关闭；向右过石桥到传送点按 **G** 进入黑风林。
4. 战斗中：先按 **Q** 青元剑气留木印，再按 **E** 赤炎火球触发「木生火·共鸣」回灵，或按 **T** 庚金剑气触发「金克木·破招」打断非首领敌人；**V** 玄水寒潮可迟滞敌人；气血不足按 **X** 回春诀回复并祛毒；**R** 灵盾、右键格挡、**F/Space** 遁术。
5. 拾取掉落：按 **I** 开行囊，点「装备」或「使用」；安全处按 **Z** 打坐回血回灵。
6. 击败黑风狼王获 30 功德、任务完成 → 原路回石灯渡悬赏板按 G →「领取奖赏」。
7. 按 **K** 保存到槽位 1；Esc 暂停 →「返回主菜单」→「读取存档」→ 槽位 1「读取」恢复。
8. 向村长请教引气入体之法，按 I 研习《引气诀》。按 C 查看主修日收益、材料、环境与冲关条件。按 I 切换主修。
9. 想试新异兽：进黑风林后在中段向北支路找赤焰妖狐（用水系玄水寒潮可迟滞并克制，小心灼烧）；向南侧乱石找玄铁残傀（用火系赤炎火球可克制其金身，物理硬拼较慢）。两者是可选挑战，击杀后的新素材目前仅作为稀有材料收藏。

## 操作键位

| 按键 | 功能 |
|---|---|
| W A S D | 移动（按住） |
| 鼠标 | 瞄准（决定普攻扇形、弹道、剑气方向） |
| 鼠标左键 | 普攻（`skill.attack.basic`，无灵力消耗，冷却 0.5 秒） |
| 鼠标右键（按住） | 格挡（减伤 50%，移速 60%，格挡中不能施法） |
| Q | 青元剑气（木·弹道，12 灵力，命中留木印） |
| E | 赤炎火球（火·范围爆炸+灼烧，18 灵力） |
| V | 玄水寒潮（水·范围+寒滞减速，15 灵力） |
| T | 庚金剑气（金·直线贯穿，16 灵力） |
| X | 回春诀（木·回复气血并驱散中毒/灼烧/寒滞，22 灵力；满血且无异常时拒绝施放且不扣灵力） |
| R | 灵盾术（土·护盾 40+神识×0.5，15 灵力，受土灵根亲和加成） |
| F / Space | 遁术（朝瞄准方向位移 3 格，10 灵力） |
| G | 交互（悬赏板 / NPC 对话 / 门 / 传送点 / 石碑） |
| Z | 打坐开关（回血回灵；移动/施法/格挡取消） |
| B | 道法图鉴（八式神通与五行连携） |
| I | 行囊与装备面板（含功法研习/切换） |
| M | 悬赏面板 |
| K | 存读档面板 |
| C | 行功录（休整、炼化、冲关） |
| N | 观人札记、请客 |
| Esc | 关闭面板 / 暂停菜单（暂停冻结模拟） |

面板打开时世界继续运行但角色输入被屏蔽；暂停菜单冻结模拟。键位重绑界面尚未实现。

## 五行连携速查

| 关系 | 规则 | 实战例子 |
|---|---|---|
| 相生·共鸣 | 旧灵印生新法：伤害 ×1.20，回灵 +5 | 木印(Q) → 火球(E)；金印(T) → 寒潮(V)；水印(V) → 青元(Q) |
| 相克·破招 | 新法克旧灵印：伤害 ×1.15；打断非首领前摇/冲锋并失衡 0.8 秒 | 木印(Q) → 庚金(T)；火印(E) → 寒潮(V)；金印(T) → 火球(E) |
| 同元素 | 仅刷新灵印，不触发连携 | 青元(Q) → 青元(Q) |
| 其他组合 | 以新元素替换旧灵印 | 木印(Q) → 寒潮(V) 留下水印 |

权威规则在 `crates/dhx-sim/src/rules.rs`（`reaction_between`、`MARK_DURATION_TICKS`、`RESONANCE_BONUS_BP`、`OVERCOME_BONUS_BP`、`OVERCOME_STAGGER_TICKS`、`CHILL_SPEED_BP`）；技能参数在 `data/skills.toml`。

## CLI 使用示例

```powershell
cargo run -p dhx-cli -- validate --data data
cargo run -p dhx-cli -- simulate --seed 2026 --out artifacts/sim-report.json --saves-root artifacts/sim-saves
cargo run -p dhx-cli -- replay --file fixtures/m1.replay.json --verify-hash
cargo run -p dhx-cli -- inspect-save --root artifacts/sim-saves --slot 1
```

- 退出码：0 通过；2 参数/配置/内容/存档错误；1 运行或验证失败。
- `simulate` 用脚本玩家（真实命令 API）跑完整闭环，将最终快照写入三槽并从槽 1 重建比较 `state_hash`（`reload_verified`）；传 `--saves-root` 可保留存档供 `inspect-save`。
- `fixtures/m1.replay.json` 是回放夹具（seed/profile/expected_*），不要用 `simulate --out` 直接覆盖。

## 配置说明

- **内容定义** `data/*.toml`（权威来源；`godot/data/` 是副本，改完需 `sync_data.ps1`）：`skills.toml`（8）、`items.toml`（31）、`enemies.toml`（8）、`quests.toml`（1）、`maps.toml`（8，由 `scripts/gen_maps.py` 生成并自检可达性）、`cultivation.toml`（修炼/突破规则）、`techniques.toml`（7 门功法，各带 `[techniques.combat]` 被动）、`recipes.toml`（5 条炼丹/炼器配方）。每个文件 `schema_version = 1`，未知字段会被拒绝；改动会改变 `content_digest`，除原版 0.7.0 到本版的指定迁移外，摘要不符时会拒绝读档。
- **技能组件**：`melee / projectile / shield / dash / beam / heal`；状态 `poison / burn / chill`。校验拒绝非法射程、宽度、治疗系数、冷却为 0 等。
- **存档**：Godot 侧 `user://saves/slots/slot_<1..3>/{manifest.json, manifest.prev.json, generations/<gen>/world.json}`；CLI 用 `--root` 指定。
- **桥接协议**：见 [docs/BRIDGE.md](docs/BRIDGE.md)（方法、命令、视图、事件字段）。

## 测试与验证

```powershell
cargo test --workspace --locked
tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --script res://tests/smoke.gd
tools\godot\Godot_v4.7.2-stable_win64_console.exe --headless --path godot --quit-after 600 --script res://tests/ui_smoke.gd
tools\godot\Godot_v4.7.2-stable_win64_console.exe --path godot --script res://tests/e2e_play.gd   # 窗口+真实输入+截图
```

M2 的 `crates/dhx-sim/tests/combat_m2.rs`（7 项）继续保留；v0.5.0 新增 `crates/dhx-sim/tests/combat_builds.rs`（7 项：四门功法被动、换修不补血蓝、读档保留、未研习主修无效、火狐受水系伤害/寒滞、残傀受火系伤害并留火印），并扩展内容加载、视图、`smoke.gd`、`ui_smoke.gd` 与 `e2e_play.gd`。当次真实计数、日志和未执行项以 [docs/TEST_REPORT.md](docs/TEST_REPORT.md) 为准；设计对照见 [docs/DESIGN.md](docs/DESIGN.md) 与 [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md)。

## 素材与许可

- 现有 `godot/assets/third_party/pixel-srpg-forge/monster/` 来自 Pixel Frog《Pixel Adventure 1/2》，CC0 1.0，已入库并随包附第三方声明；来源对应为二手核实，详见 [docs/ASSETS.md](docs/ASSETS.md)。
- 本轮 v0.5.0 **未新增第三方素材包**：赤焰妖狐与玄铁残傀的外形、五行徽记、剑虹、灵环、图标与界面均由 GDScript 程序化绘制，延续宣纸墨色/玉铜主题，避免与像素素材风格混杂或引入许可不明资源。上游 PixelSRPG-Forge 的根 MIT 不覆盖其中单包素材；`dungeon/`（Pixel_Poem，禁止再分发）不在当前工作树与发布包中。
- 如需新增素材，先直接核实原始发布页许可、登记来源与校验和，再入库；版权不明或含商业 IP 的包不复制。

## 常见问题

- **启动报「启动失败 / 无法加载内容数据」**：`godot/data/` 缺少 TOML 或校验失败；运行 `scripts/sync_data.ps1`，并用 `dhx validate --data data` 查看具体错误。
- **`GameSession` 类未找到 / 扩展未加载**：先执行一次 `--headless --path godot --import`；确认 `godot/extensions/bin/dhx_godot.dll` 是当次 `-Release` 构建产物，且 Godot ≥ 4.7。
- **读档被拒绝「content_digest 不匹配」**：仅原版 0.7.0 内容有迁移路径。其他内容请先备份存档，用写档时的游戏和数据读取。
- **按 T/X/V 没反应**：确认焦点在游戏窗口且没有面板打开；按 X 时若满血且无异常，会提示「气血充盈，无需回春」且不扣灵力；灵力不足、冷却或收招中也会有提示。
- **窗口内鼠标瞄准不动**：瞄准来自鼠标移动事件，点击窗口获得焦点后移动鼠标。

## 已知限制（如实声明）

1. **战斗仍是原型深度**：技能组件已从 4 种扩到 6 种（新增 Beam/Heal），尚未实现 Summon/Teleport/Channel；没有装备词条随机、强化、耐久、连招熟练度或完整多阶段新首领。五行连携为 M2 初值，未经大规模平衡模拟。
2. **功法与生产仍是原型深度**：功法已按主修积累五档熟练度并缩放被动/减免耗蓝，但无技能树、专属主动技、多主修同时生效或大样本平衡；生产仅有石灯渡丹炉/锻炉与5条固定成功率100%的配方，无失败产物、技能/境界加成、批量排队、NPC工坊生产、动态市场或洞府。
3. **世界范围**　手工地图为石灯渡、雾汀谷、两座山门、黑风林和 5 间室内。弟子可晋升外门→内门→真传→长老，但职级暂无分支权限、薪俸、领地或宗门内政；宗门战为战略层逐日结算（药库、兵力、灵脉、败方一名战殁者），没有实时战场、战线/士气/补给细分、跨区家庭/职业迁移、坊市、天劫及飞升。
4. **平台**：仅 Windows x86_64 实机验证；Web（Wasm）探针未做；Linux 原生/导出构建状态以 `docs/RELEASE.md` 与 `docs/TEST_REPORT.md` 的当次记录为准，不宣称 Linux 桌面图形已验证。
5. **存档迁移**：当前 `save_schema = 3`，可读取原版 0.7.0 存档，其他内容摘要不匹配会拒绝加载。旧 Godot 项目 R0–R3 迁移未执行。
6. **验证口径**：自动战斗、无头集成测试与窗口 E2E 是不同证据层；窗口截图已检查，尚未组织真人试玩。性能基准、cargo audit/deny、Miri 未执行。
