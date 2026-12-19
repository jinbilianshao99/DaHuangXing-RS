# v0.1.0 — 凡人问仙录·大荒行（DaHuangXing-RS）M1 首个可玩垂直切片

Rust 权威核心（60Hz 固定 tick、确定性随机、bevy_ecs）+ Godot 4.7.2 视图层的单机修仙 ARPG。

## 下载与安装

| 平台 | 文件 | 安装 |
|---|---|---|
| **Windows x86_64** | `DaHuangXing-RS-v0.1.0-windows-x86_64-setup.exe` | 运行安装向导，**可在「选择安装位置」页指定安装目录**（默认 `%LOCALAPPDATA%\Programs\DaHuangXing-RS`）；创建开始菜单/桌面快捷方式；无需管理员权限；带卸载程序 |
| **Linux x86_64** | `DaHuangXing-RS-v0.1.0-linux-x86_64-installer.sh` | `bash installer.sh` 交互式询问安装目录，或 `bash installer.sh --dir <目录> --yes`；默认 `~/.local/share/DaHuangXing-RS`；创建桌面菜单项与 `~/.local/bin/dahuangxing-rs` 软链接 |
| Linux 免安装 | `DaHuangXing-RS-v0.1.0-linux-x86_64.tar.gz` | 解压后运行 `DaHuangXing-RS/DaHuangXing-RS.x86_64` |
| 校验 | `SHA256SUMS.txt` | `sha256sum -c SHA256SUMS.txt` |

不提供 Web（Wasm）包：`godot` crate 0.5.6 不支持 WebAssembly 导出；不提供 macOS 包（未构建/签名）。

## 本版内容（M1 闭环）

**创建人物 → 石灯渡悬赏板接榜 → 过桥进入黑风林 → 实时战斗、拾取并穿戴装备 → 击败首领「黑风狼王」获 30 功德 → 返回悬赏板领奖 → 三槽存档 → 关闭重开后读档恢复。**

- **建角**：姓名、5 种出身（农家/孤儿/商贾/武者/修仙世家）、年龄 16–30、灵根（单/双/天）、五项属性（基础 50 + 10 点可分配）、随机开局。
- **战斗**：WASD 移动、鼠标瞄准、左键普攻、右键格挡、Q 青元剑气、E 赤炎火球（范围+灼烧）、R 灵盾术、F/Space 遁术；五行克制、灵根亲和、暴击、中毒/灼烧。
- **敌人**：黑风狼（近战）、毒藤妖（远程）、影魅（潜行突袭）、黑风狼王（半血狂暴、震地预警圈、蓄力冲锋预警线、召唤狼群）。
- **掉落/装备**：12 件装备模板（7 槽）、2 消耗品、4 材料、30 格背包；穿脱即时更新派生属性。
- **悬赏/因果**：接榜需在悬赏板前、领奖幂等、功德账本、死亡损失 10% 铜钱回村半血复活。
- **地图**：石灯渡 40×30、黑风林 56×44（确定性静态地图，圆-格碰撞与滑动）。
- **存档**：三槽、原子世代写入、blake3 校验、保留两代、最新损坏自动回退。
- **工具**：`dhx` CLI（validate / simulate / replay / inspect-save）、GDExtension `GameSession` 桥、无头/实机测试脚本。

## 操作键位

WASD 移动 · 鼠标瞄准 · 左键普攻 · 右键格挡 · Q/E/R/F 神通 · Space 遁术 · G 交互 · Z 打坐 · I 行囊 · M 悬赏 · K 存读档 · Esc 关闭/暂停

## 验证情况

- 质量门禁：`cargo fmt --check`、`cargo check --all-targets --locked`、`cargo clippy -- -D warnings`、`cargo test --workspace --locked`（**50 passed / 0 failed**）、`cargo build --release --locked` 全部通过。
- 无头：`godot/tests/smoke.gd` 0 failures、`ui_smoke.gd` 0 failures。
- 实机（Windows 窗口，真实输入事件注入）：`godot/tests/e2e_play.gd` **48 PASS / 0 FAIL**，走完整个闭环并留存 22 张截图。
- 发行包：Windows 安装包在自定义目录静默安装 → 已安装程序无头自检 `DHX_SELFTEST_OK` → 卸载清理干净；Linux 安装器在 WSL Ubuntu-24.04 安装到自定义目录 → 无头自检 `DHX_SELFTEST_OK` → 卸载干净。
- **未验证**：Linux 桌面图形环境下的画面与输入（仅无头验证）；Windows 安装向导交互界面（静默安装验证了同一脚本）；安装包未做代码签名。

## 已知限制

- M1 范围不含：修炼/突破/寿元、宗门、NPC 自主生态、交易/生产/洞府、天劫/飞升、动态剧情、音效音乐、设置界面（键位重绑/音量/全屏）。
- 存档仅 schema 1，无迁移；内容定义变更后旧档会被拒绝。
- 美术为像素风原型占位（怪物序列帧 Pixel Adventure，CC0 1.0）；界面以程序化绘制为主（宣纸墨色+玉铜主题）。发行包**不含** Pixel_Poem 的 Dungeon Asset Pack（许可禁止再分发）。
- 无性能基准数据；Linux/Web/macOS 未做完整实机验证。

## 从源码构建

见仓库 `README.md` 与 `docs/RELEASE.md`；一键构建发行包：`scripts/build_release.ps1`。
