# 开发进度（PROGRESS）

> 观测时点：2026-12-19（本机 Windows x86_64）。版本 0.1.0（未打 tag、未推送）。

## 当前状态

- **当前版本**：0.2.0
- **当前里程碑**：M3 修炼与突破 —— **已实现并通过本机验收**（在 M1 首个可玩垂直切片之上）；M2、M4–M12 未开始。
- **本轮范围**（用户确认）：直接推进到 M1 首个可玩切片；允许下载 Godot 4.7.2 便携版到项目工具目录；稀疏克隆 PixelSRPG-Forge 并挑选首批素材。

## 已完成任务

1. **M0 工程与选型**：Cargo workspace（6 crate）、`rust-toolchain.toml`（1.100.1）、`Cargo.lock`、`.gitignore`、`REQUIREMENTS.md`、Godot 4.7.2-stable 便携版、gdext 0.5.6（`api-4-7`）探针、`docs/BRIDGE.md` 契约、素材导入与许可登记（`docs/ASSETS.md`）。
2. **dhx-model**：ID/几何/五行/境界/角色档案/命令/事件/视图/存档 DTO/`DetRng`；17 项单元测试。
3. **dhx-content**：5 个 TOML 解析 + 全量校验（含地图 BFS 可达性）+ blake3 digest；4 项集成测试。
4. **内容数据**：5 技能、18 物品（12 装备+2 消耗品+4 材料）、4 敌人、1 悬赏、2 地图（`scripts/gen_maps.py` 生成并自检）。
5. **dhx-sim**：`Game` 门面、bevy_ecs 0.20、11 个固定串行系统、战斗/掉落/背包/装备/任务/功德/死亡回村、`bot.rs` 无头验收脚本玩家；6 单元 + 1 验收 + 7 玩法集成测试。
6. **dhx-save**：三槽原子存档、两代轮换、校验、回退；6 项故障注入测试。
7. **dhx-godot**：`GameSession`（16 个方法，JSON 接口）；`godot/tests/smoke.gd` 0 失败。
8. **dhx-cli**：`validate/simulate/replay/inspect-save`；9 项测试；`fixtures/m1.replay.json`。
9. **Godot 工程与 UI**：`project.godot`、`scenes/main.tscn`、`extensions/dhx.gdextension`、9 个脚本（theme/backdrop/creation/skill_slot/hud/world_view/panels/game/main）；`ui_smoke.gd` 0 失败。
10. **实机端到端**：`godot/tests/e2e_play.gd` 窗口 + 真实输入事件走完整闭环并截图 22 张；最终运行 0 FAIL。
11. **质量门禁**：`cargo fmt --check`、`cargo check --all-targets --locked`、`cargo clippy -- -D warnings`、`cargo test --locked`（50 passed）、`cargo build --release --locked` 全部通过。
12. **文档**：`README.md`、`CHANGELOG.md`、`docs/{ARCHITECTURE,DESIGN,ROADMAP,ACCEPTANCE,DECISIONS,TEST_PLAN,TEST_REPORT,PROGRESS,HANDOFF,BRIDGE,ASSETS}.md`。
13. **脚本**：`scripts/{gen_maps.py,sync_data.ps1,build_extension.ps1,check.ps1,run_godot.ps1}`。

## 正在进行的任务

- 无（M3 范围内的工作已收口；v0.2.0 发行包与 GitHub 发布见 `docs/RELEASE.md`）。

## M3（v0.2.0）完成内容（2026-12-19 迭代）

- 境界与阶段：`Realm` + `Stage`（凡人 / 炼气 1–9 层 / 筑基·结丹·元婴·化神 前中后圆满 / 飞升），`next_breakthrough` 阶梯与标签。
- 修炼：打坐实时按 `Q=B×灵根×悟性×环境` 累积修为（千分点定点）；修满自动精进小境界并提示；静室（石灯渡老槐树下 ×1.5）与灵脉（黑风林古灵脉 ×2.5）环境倍率。
- 闭关：`AdvanceWorld{days}` 按日结算修为并推进世界时间与年龄；修为圆满可冲关/寿元尽/身死时提前结束；退出原因事件 `RetreatFinished`。
- 冲关：大境界关口成功率 = base 6500 + 灵根（单 800/双 300/天 1500）+ 悟性×20 + 气运×5 + 场地；成功升入下一大境界前期并推进 14 日；失败扣当前阶段修为 50%、寿元 2 年、气血 20% 并推进 14 日；记录写入 `CultivationLog`。
- 寿元：按境界基础寿元（80/120/250/500/1000/2000）+ 增减账本；闭关/冲关推进年龄；剩余 ≤1 年提示 `LifespanWarning`（每游戏时检查）；寿尽坐化只触发一次。
- 持久化：`save_schema` 2（`PlayerSave.cultivation`/`spirit_stones`，旧字段 `serde(default)` 兼容反序列化）；`SaveStore::load_with_digest` 供桥接层校验内容 digest。
- 桥接：`Command::Breakthrough`、`Command::AdvanceWorld`；视图 `player.cultivation`（CultivationView 全字段）与 `player.spirit_stones`；桥接版本 0.2.0。
- UI：`C` 修炼面板（修为条 + 境界 + 寿元 + 环境 + 速度 + 灵石 + 打坐开关 + 闭关 1/7/30/90 日 + 冲关按钮/成功率/材料/阻塞原因）；HUD 状态行新增修为百分比与「可冲关(C)」；新事件 toast。
- 测试：`dhx-sim/tests/cultivation.rs` 8 项；`dhx-model` 22 项（含阶段/阶梯）；`cargo test --workspace --locked` 合计 **63 passed / 0 failed**（dhx-cli 9、dhx-content 4、dhx-model 22、dhx-save 6、dhx-sim 6 单元 + 1 acceptance + 7 gameplay + 8 cultivation）。
- 实机 E2E：54 PASS / 0 FAIL / 25 张截图（新增 C 面板、闭关 90 日、炼气九层圆满、冲关 → 筑基前期）。
- 发行：v0.2.0 Windows NSIS 安装包、Linux 安装器与 tar.gz，均已安装到自定义目录验证自检与卸载。
- 已知缺口：v0.1.0 旧档因内容 digest 变化不可读（无迁移代码）；修炼规则为初值未经平衡模拟；Chunk/开放世界/NPC 生态/宗门/经济/天劫仍未实现。

## 发行（2026-12-19 追加）

- 已生成并实测安装包：Windows NSIS（可指定安装目录）、Linux 自解压安装器（可 `--dir` 指定目录）与 Linux 免安装 tar.gz；校验文件 `SHA256SUMS.txt`。
- 导出 Windows/Linux 可执行文件均通过 `--headless -- --selftest`（`DHX_SELFTEST_OK`）；Linux 版在 WSL Ubuntu-24.04 无头运行验证。
- 已创建 GitHub 仓库 `jinbilianshao99/DaHuangXing-RS` 并推送 `main`，发布 Release `v0.1.0`。

## 未完成任务（M2+ 及本轮未做的设计稿事项）

- M2 战斗扩展（更多技能组件/五行连携/两种可玩打法）；M3 修炼与突破；M4 开放世界 Chunk/生成；M5 NPC 生态；M6 宗门；M7 因果/战争/动态剧情；M8 经济/生产/洞府；M9 天劫/飞升；M10 内容与美术；M11 性能与压测；M12 发布。
- 设计稿 §11.1 的 Web/Wasm M0 探针；Linux 构建验证；旧版 Godot 项目迁移 R0–R3（无源码/存档）。
- 设置界面（键位重绑、音量、全屏、抖屏/闪光开关）、音频。

## 当前测试结果

- `cargo test --workspace --locked`：**50 passed / 0 failed**（明细见 `docs/TEST_REPORT.md`）。
- `godot/tests/smoke.gd`：0 failures；`godot/tests/ui_smoke.gd`：0 failures；主场景无头 180 帧无错误。
- `godot/tests/e2e_play.gd`（窗口实机）：**0 FAIL，48 PASS，22 张截图**，退出码 0。
- `dhx replay --verify-hash`：state_hash `97d038129db1b67439085c8e35a3e29632c1b88c888c5ae968ba34537778191b`、karma 30、copper 484、ticks 6356 一致。

## 已知问题 / 限制

1. `godot/assets/third_party/pixel-srpg-forge/dungeon/`（Pixel_Poem）许可禁止再分发，公开仓库或发行前必须移除/替换（ADR-012、`docs/ASSETS.md`）。
2. 实机 E2E 的自动战斗脚本在首领战偶发死亡后重试（最终运行 attempt 0 完成、tick 5240；早期运行曾需 attempt 1）；属脚本玩家水平，不是模拟缺陷。
3. 存档仅 schema 1，无迁移；`SaveData` 未保存冷却/施法/遁术/状态/护盾过期 tick（读档后重置；护盾数值虽保存但过期 tick 恢复为 0，读档后首次施法检查会清零护盾）。
4. `SaveError::ContentDigestMismatch` 已定义未被 `SaveStore` 返回；内容不一致由 `Game::from_save` 报 `invalid_save`。
5. `SlotManifest.summary.realm_label` 固定 "凡人"，`map_name` 存地图 ID。
6. 实机 E2E 通过引擎内 `Input.parse_input_event` 注入真实输入事件（同一 Input 管线），非 OS 级鼠标键盘；本会话 CUA 授权超时不可用。
7. 未做人工目视 UI 复核（会话模型不支持读图）；截图已留存供人工查看。
8. Linux / Web / 性能基准 / cargo audit / Miri 未执行。

## 下一步工作

1. 人工打开 `tools/godot/Godot_v4.7.2-stable_win64.exe --path godot` 目视复核 22 张截图对应的界面与手感，按反馈调整布局/配色/数值。
2. 公开仓库或发行前处理 `dungeon/` 素材许可（替换为 CC0/自制，或取得授权）。
3. 决定 Web 试玩策略（做 gdext Wasm 探针，或明确桌面先行）。
4. 启动 M2（战斗扩展）或 M3（修炼与突破），先补 `docs/ARCHITECTURE.md` 中列出的 `AdvanceWorld` 批量时间推进设计。