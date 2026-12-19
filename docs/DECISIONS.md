# 架构决策记录（DECISIONS）

> 每条含背景 / 决策 / 替代方案 / 后果。日期均为 2026-12-19（M0–M1 开发当日）。
> 设计总纲见根目录 `DaHuangXing-RS-Design-v2.0.md`；与设计稿不同之处在条目中显式说明。

## ADR-001 引擎与绑定版本冻结
- **背景**：设计稿写“Godot 4.x + godot-rust（gdext）”，未锁定确切版本；本机原先未安装 Godot。
- **决策**：Godot **4.7.2-stable** 官方 Windows x86_64 便携版放在 `tools/godot/`（不入库）；Rust 绑定用 `godot = 0.5.6`（feature `api-4-7`）；工具链 `rust-toolchain.toml` 固定 1.100.1（Edition 2024，resolver 3）。
- **替代方案**：Godot 4.5.2 LTS（gdext 兼容更久）；纯 egui/bevy UI（偏离设计稿的 Godot 场景/素材路线）。
- **后果**：扩展以 API 4.7 编译，运行时须 ≥ 4.7；`godot` crate 只提供到 `api-4-7` 的 feature。探针已验证：`Godot_v4.7.2-stable_win64 --version` → `4.7.2.stable.official.ed1daf0bf`；无头加载扩展日志 “Initialize godot-rust (API v4.7.stable.official, runtime v4.7.2.stable.official)”。

## ADR-002 核心 crate 划分与依赖方向
- **背景**：设计稿 §11.2 给出 6 个 crate 的意图，并要求 sim 不依赖 save、不依赖 Godot。
- **决策**：`dhx-model`（DTO/ID/几何/RNG，无 ECS/IO）← `dhx-content`（5 个 TOML 加载与校验）← `dhx-sim`（bevy_ecs 独立使用，权威规则）← `dhx-godot`（cdylib 桥）与 `dhx-cli`（bin `dhx`）组装；`dhx-save` 只依赖 `dhx-model`。`SaveData` 定义在 `dhx-model`，由 `Game::snapshot()` 产出、`SaveStore` 落盘、`Game::from_save()` 重建。
- **替代方案**：每个子系统一个 crate（初期即循环依赖）；save 依赖 sim（破坏可替换存储适配）。
- **后果**：sim 不引入文件路径/墙钟/Godot；CLI 不链接 GDExtension；桥与 CLI 共用同一套 `Game` API。

## ADR-003 逻辑坐标使用定点整数
- **背景**：设计稿要求逻辑坐标整数/定点，避免浮点进入权威状态与跨平台哈希漂移。
- **决策**：`Pos/Vec2` 为 `i32` 子单位，`TILE_UNITS = 1000`（1 格 = 32 px ⇒ 1 px = 31.25 子单位）；输入方向 `Vec2::from_input` 对角线乘 0.7071（707）；扇形判定用 `cos_deg_bp` 把 libm 结果先舍入到 1e-4 再做整数比较。
- **替代方案**：f32 坐标 + 容差（跨平台哈希不稳，回放难复现）。
- **后果**：渲染层负责 `子单位 × 32 / 1000` 换算；所有碰撞、伤害距离、弹道均整数运算。

## ADR-004 确定性随机：blake3 派生 + SplitMix64
- **背景**：设计稿 §11.1 候选含 `rand_chacha`，并要求随机流按世界 seed + 稳定标识派生。
- **决策**：`DetRng::stream(world_seed, domain, a, b)` 以 blake3(seed‖domain‖a‖b) 取前 8 字节作初态，SplitMix64 生成；域名字符串区分用途（`loot`/`crit`/`status`/`pstatus`），算法版本常量 `RNG_ALGORITHM_VERSION = 1`。未引入 `rand_chacha`。
- **替代方案**：`rand_chacha` + `SeedableRng::from_seed`（可行但多一个依赖；且需要自己保证流隔离）。
- **后果**：减少依赖；同 seed 同命令序列得到同 `state_hash`（`gameplay.rs::same_seed_and_commands_replay_identically` 验证）。掉落按 (seed, "loot", 敌人稳定 ID, 条目序号) 独立抽样，不共享序列。

## ADR-005 内容定义：5 个 TOML + 全量校验 + digest
- **背景**：设计稿 §12 要求 schema_version、严格校验、启动失败不生成半个世界。
- **决策**：`data/{skills,items,enemies,quests,maps}.toml`，每个文件顶层 `schema_version = 1`；`ContentRegistry::from_sources` 先全量解析（含未知字段拒绝）再交叉校验：ID 唯一与命名空间前缀、数值区间、远程/突袭/首领必备参数、掉落引用物品存在、任务引用敌人存在、出身初始物品存在、地图尺寸/图例/行宽/出生点与实体可达性（BFS）、传送点目标合法、敌人稳定 ID ≥ 1000 且不重复；`digest` 为 5 个文件（文件名 + 内容）的 blake3，随存档记录并在读档时比对。
- **替代方案**：单一内容大文件（难以按域维护）；运行时松散校验（错误推迟到玩法中）。
- **后果**：`dhx validate --data data` 与 `cargo test -p dhx-content` 覆盖正常/重复 ID/缺失引用/摘要敏感度。

## ADR-006 存档：三槽 + 世代轮换 + 校验 + 回退
- **背景**：设计稿 §12 要求三槽、不可变快照、临时世代、校验、保留至少两代、拒绝损坏且不覆盖原档。
- **决策**：`<root>/slots/slot_<1..3>/{manifest.json, manifest.prev.json, generations/<gen>/world.json}`。`save` 先写新世代（临时文件 + `sync_all` + rename），把旧 manifest 复制为 `manifest.prev.json`，再原子替换 `manifest.json`，保留最近 2 代；`load` 先试 `manifest.json`，失败回退 `manifest.prev.json` 并标记 `used_fallback`；全部损坏返回 `AllGenerationsCorrupt` 且不改动任何文件。负载上限 16 MiB（`MAX_PAYLOAD_BYTES`）；清单含 magic/槽位/schema/digest/seed/tick/calendar/generation/payload_len/blake3 hash。
- **替代方案**：SQLite 存储（多一个原生依赖，设计稿倾向结构化文件起步）；单文件覆盖写（断电即丢）。
- **后果**：`dhx-save/tests/store.rs` 6 项测试覆盖往返、槽位隔离/非法槽、最新负载损坏回退、清单损坏回退、两代全坏不覆盖、inspect 校验。未实现逐 schema 迁移（当前只有 schema 1）。

## ADR-007 桥接：GameSession 全 JSON 字符串接口
- **背景**：GDScript 与 Rust 的 DTO 数量多（视图快照约 30 字段），逐属性 `#[func]` 会膨胀绑定层；设计稿要求桥 DTO 带版本与严格校验。
- **决策**：`GameSession`（`RefCounted`）仅暴露 14 个方法：`setup / creation_options / new_game / load_game / enqueue_command / step / get_view / get_map / drain_events / request_save / list_slots / inspect_slot / is_loaded / state_hash / shutdown`，入参与返回值均为 JSON 字符串（`serde_json`），错误统一 `{"ok":false,"error":{"code","message"}}`；`step(delta)` 单次上限 0.25 s。字段级契约冻结在 `docs/BRIDGE.md`。
- **替代方案**：`Dictionary`/`Array` 直接互转（gdext 0.5 的 `Variant` 转换对嵌套结构仍要手写）；为每个字段暴露 getter（绑定代码量爆炸）。
- **后果**：Godot 端 `JSON.parse_string` 后所有数字为 float，UI 统一用 `int()`/`float()` 转换；每次 tick 传一次完整快照 JSON（M1 规模下单帧数据约几 KB）。

## ADR-008 建角属性：基础 50 + 10 点池，出身事后加成
- **背景**：设计稿要求属性 1–100、默认中值 50、点数分配与随机开局受合法范围约束；未规定可分配点数。
- **决策**：五项属性（根骨/悟性/气运/神识/气质）基础 50，可分配池 10 点（单项上限 60，总和 ≤ 260），年龄 16–30，姓名 1–16 字且无控制字符；出身提供额外属性修正（如武者 根骨+3 悟性+2、修仙世家 神识+3 悟性+2），在分配后叠加并夹到 1–100；`CharacterProfile::validate` 是唯一校验入口，前端 `creation.gd` 用同一套规则。
- **替代方案**：可分配 20 点（角色过强，压缩战斗张力）；出身只改起始物品（设计稿要求“不仅是属性加减”）。
- **后果**：`creation.gd` 与后端双重校验；随机开局用 `RandomNumberGenerator` 生成 profile 后仍经后端校验。

## ADR-009 五行与灵根
- **背景**：设计稿 §2.2 给出克制 1.25 / 受克 0.8 / 其他 1.0 与相生相克环。
- **决策**：`Element` 五属性，`element_multiplier_bp` 实现 相克 12500 / 受克 8000 / 其余 10000；`SpiritualRoot` 在 M1 支持 `Single{element}` / `Dual{first,second}` / `Heavenly`（未实现变异灵根与特殊灵体）；灵根对匹配元素的技能伤害亲和 +10%（天灵根全元素 +15%），与五行倍率相乘后再按基点舍入。只有技能自身声明了元素才吃灵根亲和（普攻/护盾/遁术不吃）；普攻若主武器带元素，则吃五行克制但不吃灵根亲和。
- **替代方案**：多灵根用“五行归一”等复杂机制（M1 不做）。
- **后果**：木灵根角色用青元剑气对土属性狼王为 1.25×1.10 ≈ 1.375；`rules.rs` 单元测试锁定数值。

## ADR-010 战斗伤害公式与防御/格挡/暴击
- **背景**：设计稿 §3.2 给出 `D = A × K × E × C × 100/(100+R)`。
- **决策**：`compute_damage(attack, multiplier_bp, element_bp, is_crit, defense, defending)`：四个基点乘数（K 技能倍率、E 五行×灵根亲和、C 暴击 15000/10000、格挡 5000/10000）全部乘入 `i128` 分子，分母为 `10000^4 × (100+R)`，单次四舍五入，攻击为 0 返回 0，否则最低 1；防御下限 0。格挡为按住右键（移速 ×60%，格挡中不能施法），护盾先吸收并产生 `shield_broken` 事件。
- **替代方案**：逐乘数分步整除（舍入误差累积，设计稿明确要求统一舍入）。
- **后果**：曾出现分母少一个 10000 导致一次伤害 105197 的缺陷（已修复，验收测试与 40 秒实机 E2E 均通过）；`rules.rs` 测试覆盖普攻/格挡/暴击/克制/零攻击/超高防御。

## ADR-011 M1 敌人、掉落与数值
- **背景**：设计稿 §3.2 要求 M1 做 3 类敌人（近战、远程、突袭）+ 黑风林首领、4 神通；§0.1 要求击败首领获 30 功德；闭环要求“拾取并穿戴”。
- **决策**：
  - 技能 5 个：`skill.attack.basic`（普攻，LMB，扇形 110° 射程 13 格）、`skill.sword.qingyuan`（Q，木，弹道）、`skill.fire.fireball`（E，火，AoE + 灼烧）、`skill.support.spirit_shield`（R，护盾 = 40 + 神识×0.5，持续 5 秒）、`skill.movement.dun`（F/Space，12 tick 位移 30 格）。
  - 敌人 4 种：`enemy.wolf`（近战，土）、`enemy.vine`（远程毒藤，木，中毒）、`enemy.shade`（突袭潜行，水）、`enemy.boss.wolf_king`（首领，700 HP，半血狂暴、震地预警、蓄力冲锋、召唤 2 狼，`karma_reward = 30`）。
  - 物品 18 个：12 件装备（主武器 3 / 衣甲 3 / 头部 2 / 鞋履 2 / 饰品 2）、2 个消耗品（金创药 +80 HP、回气丹 +60 MP）、4 种材料。
  - 掉落：狼 → 狼皮 60%、草鞋 35%；毒藤妖 → 灵草 60%、布衣 100%；影魅 → 幽影尘 50%、护身符 100%；狼王 → 狼王内丹 100%、狼皮 2–3、玄铁甲 100%、铁盔 100%。保底装备保证“拾取并穿戴”稳定可达。
  - 地图：石灯渡 40×30（6 NPC、悬赏板、桥与传送点）、黑风林 56×44（14 个敌人含首领）。
- **替代方案**：掉落完全随机（闭环验收不稳定）；多 Boss/多任务（超出 M1 范围）。
- **后果**：`dhx simulate` 在 seed 2026 下 6356 tick 完成整条闭环（0 死亡、23 次拾取、6 件装备）；`bot.rs` 与实机 E2E 均通过。

## ADR-012 美术素材：原型占位与许可风险
- **背景**：用户指定可用 GitHub 开源素材包 `Huu-Yuu/PixelSRPG-Forge` 作为 UI 素材来源；设计稿 §10 要求“素材目录记录来源、作者、许可证、修改、适用平台；禁止未授权商业素材，临时素材必须标为占位”。
- **决策**：以 `--filter=blob:none --sparse` 稀疏克隆该仓库（commit `5ff74c28ea96798d43e55cafbabbee80c8945a4f`）到 `.staging/` 后只取两包，按原相对路径解压到 `godot/assets/third_party/pixel-srpg-forge/`，逐文件与 zip 内 sha256 比对，复制上游 LICENSE，写 `README.md` 与 `docs/ASSETS.md` 逐项登记来源/许可/核实等级：
  - `monster.zip` → **Pixel Adventure 1/2**（Pixel Frog，**CC0 1.0**，itch 原页直接核实）→ 可用于任何用途。
  - `2D Pixel Dungeon Asset Pack.zip` → **2D Pixel Dungeon Asset Pack**（**Pixel_Poem**，itch 原页直接核实）→ 自定义许可：可免费/商用/修改、无需署名、**禁止再分发或转售**。此前曾误以为对应 0x72 CC0 素材，经检索否定并更正。
  - 明确**排除**：`Skill_Icons-MapleStory.zip`（疑似商业 IP）、`CleanCity.zip`、`FarmLife.zip`、`Basement of a Thief.zip`、`IconsPropsMonsters.zip`（许可不明/受限），未复制任何文件。
  - 像素风与设计稿“国风水墨”目标的差异记为已知差距；游戏 UI 采用自绘程序化样式（`theme.gd`/`backdrop.gd`），怪物贴图仅在存在时加载（`world_view.gd` 的 `_try_load`），缺失自动回退形状绘制。
- **替代方案**：只用程序化占位图形（零许可风险，但用户要求引入素材包）；找国风水墨开源包（未找到许可清晰的成套素材）。
- **后果**：**公开仓库或对外发行前必须移除或替换 `dungeon/` 包**（或取得作者授权）；`monster/`（CC0）可保留。收尾处理：`dungeon/` 已加入 `.gitignore`、未纳入 git，仅留本地工作树；当前游戏代码不依赖该目录（`world_view.gd` 只尝试加载 `monster/` 贴图，缺失回退形状绘制）。仓库仅本地提交，未推送远程。

## ADR-013 M1 范围与未实现项
- **背景**：设计稿 §0.1 首个可玩验收只覆盖闭环；§15 列出 M0–M12。
- **决策**：M1 实现闭环所需的最小完整系统：建角、两张地图、移动/碰撞、5 技能、4 敌人、掉落/背包/装备、1 悬赏、功德账本、三槽存档、CLI 4 命令、桥接、Godot UI（主菜单/建角/世界+HUD/行囊/悬赏/对话/存读/暂停/结算）。**不做**：修炼与突破、宗门、NPC 生态（NPC 为静态对话体）、经济/交易/生产、天劫/飞升、旧档迁移（无旧档）、Web/Wasm、Linux 构建、手柄。
- **替代方案**：先做 NPC 生态或经济（偏离“先闭环”的里程碑顺序）。
- **后果**：`docs/ROADMAP.md` 标出 M2–M12 未开始；`README.md` 的“已知限制”如实列出。
