# v0.2.0 — 凡人问仙录·大荒行（DaHuangXing-RS）M3 修炼与突破

在 v0.1.0（M1 首个可玩垂直切片）基础上加入**修炼、境界、寿元、闭关与冲关突破**。Rust 权威核心 + Godot 4.7.2 视图层。

## 下载与安装

| 平台 | 文件 | 安装 |
|---|---|---|
| **Windows x86_64** | `DaHuangXing-RS-v0.2.0-windows-x86_64-setup.exe` | 运行安装向导，**可在「选择安装位置」页指定安装目录**（默认 `%LOCALAPPDATA%\Programs\DaHuangXing-RS`）；创建开始菜单/桌面快捷方式；无需管理员权限；带卸载程序 |
| **Linux x86_64** | `DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh` | `bash installer.sh` 交互式询问安装目录，或 `bash installer.sh --dir <目录> --yes`；默认 `~/.local/share/DaHuangXing-RS`；创建桌面菜单项与 `~/.local/bin/dahuangxing-rs` 软链接 |
| Linux 免安装 | `DaHuangXing-RS-v0.2.0-linux-x86_64.tar.gz` | 解压后运行 `DaHuangXing-RS/DaHuangXing-RS.x86_64` |
| 校验 | `SHA256SUMS.txt` | `sha256sum -c SHA256SUMS.txt` |

不提供 Web（Wasm）与 macOS 包。

## 本版新增（M3）

- **修炼**：打坐（Z）或修炼面板（C）中「打坐」每秒按环境倍率获得修为；闭关（1/7/30/90 日）批量推进世界时间并按日结算修为，遇到「修为圆满可冲关、寿元耗尽、身死」提前结束。
- **境界与阶段**：凡人 → 炼气一至九层 → 筑基/结丹/元婴/化神（前·中·后·圆满）；小境界修为圆满后自动精进并提示「境界精进」。
- **冲关（大境界突破）**：修为圆满且处于大境界关口时可在修炼面板「冲关！」；成功率由基础值 + 灵根 + 悟性 + 气运 + 场地（静室/灵脉）计算并显示；成功升入下一大境界前期，失败损失当前阶段修为的 50%、寿元 2 年、部分气血并计入历史；冲关耗时 14 日（世界时间推进、年龄增长）。
- **寿元**：按境界基础寿元（凡人 80 / 炼气 120 / 筑基 250 / 结丹 500 / 元婴 1000 / 化神 2000）+ 增减账本计算；闭关/冲关推进年龄；寿元将尽提示，寿尽坐化（仅触发一次）。
- **修炼环境**：石灯渡·老槐树下（静室 ×1.5）；黑风林·古灵脉（×2.5，坐标 50,24 附近 3 格）。
- **数据**：`data/cultivation.toml`（全部数值与地点可配置，改后需 `scripts/sync_data.ps1`）；新增材料「下品灵石」。
- **存档升级**：`save_schema` 2（新增 `player.cultivation`、`player.spirit_stones`）；读档时校验内容 digest，不匹配拒绝并提示（v0.1.0 旧档因内容变更不可读，见下）。
- **界面**：HUD 显示修为百分比与「可冲关(C)」；C 键打开修炼面板（修为条、环境、速度、灵石、打坐开关、闭关选项、冲关按钮与成功率/材料/阻塞原因）。
- **测试**：新增 `crates/dhx-sim/tests/cultivation.rs` 8 项；实机 E2E 增加 C 面板 → 闭关 90 日 → 炼气九层圆满 → 冲关 → 筑基前期 的验证与截图（25 张）。

## 兼容性与已知变化

- **v0.1.0 存档不可直接读取**：内容 digest 变化（新增 cultivation.toml、下品灵石），加载会被拒绝并提示。请开新档。（存档 schema 字段已为升级预留，但本轮未实现旧档迁移。）
- 回放夹具 `fixtures/m1.replay.json` 的 `state_hash` 已更新为 `19911e21eacf53f1a5063bfe862a520c38b7e40deb6adc2eb4ee09dee858bb6a`（内容 digest `7d7130ca…e2558b9f6`）。
- 其它 v0.1.0 内容（M1 闭环、5 技能、4 敌人、19 物品、2 地图、三槽存档、CLI 4 命令）保持不变。
- 未提供：Web、macOS；Linux 桌面图形环境未实机验证（WSL 无头自检通过）。

## 验证摘要

- `cargo test --workspace --locked`：全部通过（含 dhx-model 22、dhx-sim 单元 6 + acceptance 1 + gameplay 7 + cultivation 8、dhx-content 4、dhx-save 6、dhx-cli 9）。
- `cargo fmt --check` / `cargo check --all-targets --locked` / `cargo clippy -- -D warnings` / `cargo build --release --locked`：通过。
- Godot 无头：`smoke.gd` 0 failures、`ui_smoke.gd` 0 failures、`--headless -- --selftest` → `DHX_SELFTEST_OK`。
- 实机 E2E（窗口 + 真实输入事件）：54 项 PASS、0 FAIL、25 张截图；包含修炼面板、闭关、冲关到筑基前期。

## 从源码构建

见仓库 `README.md` 与 `docs/RELEASE.md`；一键构建发行包：`scripts/build_release.ps1`。