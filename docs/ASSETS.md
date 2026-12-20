# 素材来源清单（ASSETS）

## v0.8.0 原创素材

使用内置 image_gen 生成，未下载新素材包。以下按成品重述生成提示，原始逐字提示未留存。渲染器只在绘制时切片，保留透明通道。

| 文件 | 生成提示 |
|---|---|
| [village.png](../godot/assets/dahuang/village.png) | 正方形透明背景，3×3 分隔的古风俯视像素画，村长宅、茅屋、铁匠铺、药庐、客栈、山门、老槐、花树和竹石。统一日光，无字，物件完整分离。 |
| [residents.png](../godot/assets/dahuang/residents.png) | 透明正方形 3×3 全身人物图集，修士、老村长、婆婆、铁匠、药童、货郎、孩童、樵夫和掌柜，古风像素画，略俯视，清晰轮廓，无字。 |
| [meadow.png](../godot/assets/dahuang/meadow.png) | 正俯视可平铺草地，低对比的绿色手绘草叶与零星细小花石，满幅不透明，无路径、建筑、人物与文字。 |

> 适用范围：M1 原型阶段的第三方占位素材。
> 最近核对：2026-12-19（核对方式：直接打开原始 itch 页面；检查 zip 内容；拉取 TMHSDigital 目录仓库快照检索）。
> 上游聚合仓库：<https://github.com/Huu-Yuu/PixelSRPG-Forge>，commit `5ff74c28ea96798d43e55cafbabbee80c8945a4f`。

## 1. 原型占位声明

- PixelSRPG-Forge 根目录的 `LICENSE` 为 MIT，但只覆盖其**收集与组织方式**。其 README 明确声明：素材来自互联网下载与购买，无法确认全部素材版权，商业使用风险自担，商业项目建议替换为有明确授权的素材。
- 因此本次落盘素材**只作为原型占位与内部开发验证**，不是正式发布素材集，也不以 MIT 作为各素材的许可依据。
- 每个来源包单独核实并登记如下；上游 `LICENSE` 原文副本保存在 `godot/assets/third_party/pixel-srpg-forge/LICENSE.upstream`。

## 2. 素材清单

| 包名（staging 内） | 原始作者 | 来源 URL | 许可证 | 核实方式与状态 | 落盘目录 | 文件数 | 字节数 |
| --- | --- | --- | --- | --- | --- | ---: | ---: |
| `2D Pixel Dungeon Asset Pack.zip`（`Asset_Packs_素材套图/`） | Pixel_Poem | <https://pixel-poem.itch.io/dungeon-assetpuck> | **自定义免费许可（非 CC0，无 SPDX 标识）**：允许免费与商业项目使用、可修改、无需署名；**禁止再分发与转售** | 已直接打开 itch 原页核对（2026-12-19）；此前据 TMHSDigital 目录推定的 0x72 / CC0-1.0 对应经核查不成立（见 3.1） | `godot/assets/third_party/pixel-srpg-forge/dungeon/` | 184（PNG 183、GIF 1） | 222,194 |
| `monster.zip`（`Characters_角色人物/`） | Pixel Frog（Pixel Frog Assets） | <https://pixelfrog-assets.itch.io/pixel-adventure-1>、<https://pixelfrog-assets.itch.io/pixel-adventure-2> | CC0 1.0 Universal | 已直接打开两处 itch 原页核对 CC0（2026-12-19）；包与来源的对应关系为二手（moonbitlang/pixel-adventure.mbt NOTICE），见 3.2 | `godot/assets/third_party/pixel-srpg-forge/monster/` | 97（全部 PNG） | 151,043 |
| **合计** | — | — | — | — | — | **281** | **373,237** |

落盘规则：`dungeon/<原 zip 内相对路径>` 与 `monster/<原 zip 内相对路径>`，保留原目录层级与文件名，未改名、未增删内容；两个目录合计 63 个目录（dungeon 42、monster 21）。

## 3. 逐项核实记录

### 3.1 `2D Pixel Dungeon Asset Pack.zip` — Pixel_Poem

- **此前前提（不成立）**：有说法称 TMHSDigital/Free-Game-Dev-Assets 的 `catalog/2d/ox72-dungeon-tileset.md` 将该 zip 对应到 0x72 的 16x16 Dungeon Tileset 并标注 CC0-1.0。
- **核查**：2026-12-19 拉取该 catalog 文件（描述的是 <https://0x72.itch.io/16x16-dungeon-tileset>，CC0），并下载该仓库 `main` 分支完整归档检索全部 802 个文本文件：`2D Pixel Dungeon`、`Pixel_Poem`、`pixel-poem`、`dungeon-assetpuck` 均 0 命中。该目录未建立此 zip 的映射。
- **zip 内容**：仅素材文件（183 PNG + 1 GIF），不含 README/LICENSE 等作者或许可说明；顶层目录 `2D Pixel Dungeon Asset Pack/`，含 `Dungeon_Tileset.png`、`Dungeon_Character.png`、`Dungeon_Character_2.png`、`interface/`、`items and trap_animation/`、`Character_animation/`（skeleton、vampire、priest 等 idle 帧）。
- **实际来源**：包名、文件结构与 itch 页面一致，原始作者为 **Pixel_Poem**，原页标题 “2D Pixel Dungeon Asset Pack by Pixel_Poem”。原页 LICENCE 段落原文：

  > LICENCE : This asset pack can be used in free and commercial projects. You can modify it to suit your own needs. Credit is not necessary, but appreciated. You may not redistribute it or resell it.

- **结论与影响**：该包**不是 CC0-1.0**。可免费与商用、可修改、无需署名（署名受欢迎），但**禁止再分发与转售**。因此该目录只能留在本地原型环境；若本仓库对外公开或分发（含把素材单独打包），必须先移除或替换 `dungeon/`，或向原作者取得授权。
- 原页另提到作者有付费新版本（$2）；本 zip 内容与页面所列免费包一致。

### 3.2 `monster.zip` — Pixel Frog

- **zip 内容**：仅 97 个 PNG（20 个怪物目录：AngryPig、Bat、Bee、BlueBird、Bunny、Chameleon、Chicken、Duck、FatBird、Ghost、Mushroom、Plant、Radish、Rino、Rocks、Skull、Slime、Snail、Trunk、Turtle），不含作者/许可说明。
- **二手对应**：moonbitlang/pixel-adventure.mbt 的 `NOTICE`（2026-12-19 读取原文）标注 `pixel_adventure` 素材为 Pixel Adventure 1 与 Pixel Adventure 2，作者 Pixel Frog，许可 CC0 1.0。本 zip 含 20 个怪物目录，与 Pixel Adventure 2 页面“20 enemy characters”数量吻合。
- **直接核对**：两处 itch 原页（Pixel Adventure 1、Pixel Adventure 2）均写明：

  > License: These assets are released under a Creative Commons Zero (CC0) license. You can distribute, remix, adapt, and build upon the material in any medium or format, even for commercial purposes. Attribution is not required.

- **结论**：CC0 1.0 Universal，可商用、可修改、可再分发，无需署名。未逐文件与上游原始下载包做哈希比对（zip 未附带来源元数据）。

## 4. 排除清单（未复制，仅登记）

以下 staging 内压缩包未解压、未复制到仓库任何位置：

| 文件名 | staging 位置 | 大小（字节） | 排除原因 |
| --- | --- | ---: | --- |
| `Skill_Icons-MapleStory.zip` | `.staging/PixelSRPG-Forge/Skill_Icons_技能图标/` | 2,966,411 | 疑似商业 IP（MapleStory/冒险岛）素材，版权与授权不明 |
| `CleanCity.zip` | `.staging/PixelSRPG-Forge/Asset_Packs_素材套图/` | 1,448,203 | 版权不明/受限，未核实来源与许可 |
| `FarmLife.zip`（staging 实际文件名首字符为 U+200B 零宽空格） | `.staging/PixelSRPG-Forge/Asset_Packs_素材套图/` | 1,889,902 | 版权不明/受限，未核实来源与许可 |
| `Basement of a Thief.zip` | `.staging/PixelSRPG-Forge/Asset_Packs_素材套图/` | 137,267 | 版权不明/受限，未核实来源与许可 |
| `IconsPropsMonsters.zip` | `.staging/PixelSRPG-Forge/UI_Elements_界面元素/` | 179,120 | 版权不明/受限，未核实来源与许可 |

`.staging/PixelSRPG-Forge/` 其余未列入本清单的内容本轮同样未复制。

## 5. 后续替换要求

1. **发布前必须替换**：正式发布（公开仓库、试玩包、商业版本）前，移除或替换 `dungeon/`、`monster/` 占位素材，替换为许可明确（CC0、可商用且可再分发，或自有/已购授权）的素材。
2. **`dungeon/` 优先处理**：Pixel_Poem 许可禁止再分发；仓库一旦公开，必须先从历史与工作树中移除该目录，或取得原作者书面授权。
3. **替换后同步登记**：更新本文件的包名、原始作者、来源 URL、许可证（SPDX）、核实方式与日期、落盘目录、文件数、字节数，并在素材目录保留对应许可原文副本。
4. **入库门槛**：新增第三方素材须先直接打开原始发布页核实许可并登记；来源不明或含商业 IP 的素材一律不复制。
5. **风格差异**：本批素材为像素风，与项目目标“东方玄幻、宣纸墨色与玉石/古铜饰边”存在差异，需在 ADR 记录；替换时评估风格一致性。

## 6. 入库状态（2026-12-19 收尾补充）

- `godot/assets/third_party/pixel-srpg-forge/dungeon/`（Pixel_Poem，禁止再分发）**未纳入 git**：已写入 `.gitignore`，仅保留在本地工作树作原型占位。当前游戏代码不依赖该目录（`world_view.gd` 只尝试加载 `monster/` 下的贴图，缺失时回退为程序化绘制），删除该目录不影响构建与运行。
- `godot/assets/third_party/pixel-srpg-forge/monster/`（Pixel Frog，CC0 1.0）已纳入 git。
- 上游 `LICENSE.upstream`、`README.md` 与 `docs/ASSETS.md` 已纳入 git。
- 若后续需要 `dungeon/` 素材：从上游聚合仓库稀疏检出 `Asset_Packs_素材套图/2D Pixel Dungeon Asset Pack.zip` 解压到同名目录即可；公开发布前仍须按 §5 替换或取得授权。**当前工作树实测 `godot/assets/third_party/pixel-srpg-forge/dungeon/` 不存在**，仅有 `monster/` 已入库。

## 7. v0.4.0（M2）素材核对补充

- 本轮**未新增第三方素材包**。新增的八格技能栏五行汉字徽记、敌人灵印、剑气剑虹、连携灵环/飘字、道法图鉴均为 GDScript `_draw`/Theme 程序化绘制，不涉及外部版权；既有无障碍的颜色编码同时配有汉字/形状/文字。
- `world_view.gd` 仍只加载已登记的 CC0 `monster/` 下 `Rino/Idle (52x34).png`、`Plant/Idle (44x42).png`、`Ghost/Idle (44x30).png` 作为黑风狼/毒藤妖/影魅原型贴图（缺失时程序化回退）；来源与许可等级仍按 §2/§3.2：原始 itch 页 CC0 一手核实，zip 与上游对应为二手。
- 发布前检查口径不变：`dungeon/` 不存在于工作树、Git 跟踪与导出包；未来如选用 PixelSRPG-Forge 其他包，须逐包以原始发布页核实，不能引用聚合仓库根 MIT 或目录映射作为单包许可依据。

## 8. v0.5.0 素材核对补充

- 本轮**未新增或下载任何第三方素材包**，未改动已入库 CC0 怪物序列帧、许可副本或第三方声明中的素材来源清单。
- 新增敌人赤焰妖狐（橙红狐身、双耳、火焰尾、亮眼余烬）与玄铁残傀（宽肩暗钢、蓝核、金眼）由 `godot/scripts/world_view.gd::_draw_enemy_shape` 用 Godot CanvasItem 图元原创绘制；新掉落火狐尾羽/玄铁傀心在行囊中按通用物品列表文字显示（当前 UI 未使用物品 `icon` 字段绘制图标）。它们不依赖外部贴图，不增加署名或再分发条件。
- 既有旧敌的 CC0 像素贴图仍为原型占位；新敌的矢量式自绘与旧敌像素风存在风格差异，属已知表现取舍，需人工试玩评估。发布前 `dungeon/` 零命中的检查不变。

## 9. v0.6.0 素材核对补充

- 本轮**未新增或下载第三方素材**。新增工坊丹炉（青铜三足炉与丹火）和锻炉（石膛、铁砧面、橘红炉火）由 `world_view.gd::_draw_interactable` 原创程序化绘制；新丹药/法衣/重甲沿用通用文字列表显示，无新贴图、许可或署名义务。旧 CC0 怪物占位与 `dungeon/` 零命中口径不变。

## 10. v0.7.0 素材核对补充

- 熟练度为纯规则/数值与现有文字界面变化，无新美术、音频、字体或第三方包；沿用 v0.6.0 资产与许可口径。

## 11. v0.9.0 扩图与四宗素材补充

- 从工作区 `游戏素材/PixelSRPG-Forge-main/Characters_角色人物/monster` 复制五张已登记 CC0 Pixel Frog《Pixel Adventure》Idle 序列帧到 `godot/assets/third_party/pixel-srpg-forge/monster/monster/`：Slime `Idle-Run (44x30).png`、Turtle `Idle 1 (44x26).png`、Bee `Idle (36x34).png`、Mushroom `Idle (32x32).png`、Bat `Idle (46x30).png`。`world_view.gd` 将它们用于赤焰妖狐、玄铁残傀与四宗弟子；来源/许可沿用既有 CC0 一手核实口径。
- 未复制 `Asset_Packs_素材套图`（含禁止再分发的 Pixel_Poem dungeon）、建筑大图、3 万张小图标或许可不明的 `other_其他素材`；这些素材不直接进入游戏运行时。发布前 `dungeon/` 零命中检查不变。
