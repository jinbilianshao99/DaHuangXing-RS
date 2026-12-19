# 发行与安装（RELEASE）

> 版本 0.2.0（M3 修炼与突破，建立在 M1 首个可玩垂直切片之上）｜2026-12-19｜GitHub：<https://github.com/jinbilianshao99/DaHuangXing-RS>

## 1. 发行产物（GitHub Release `v0.2.0`；`v0.1.0` 为上一版）

| 文件 | 平台 | 说明 |
|---|---|---|
| `DaHuangXing-RS-v0.2.0-windows-x86_64-setup.exe` | Windows x86_64 | NSIS 安装向导，**可在「选择安装位置」页指定安装目录**（默认 `%LOCALAPPDATA%\Programs\DaHuangXing-RS`）；创建开始菜单与桌面快捷方式；带卸载程序与「应用和功能」注册项；无需管理员权限 |
| `DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh` | Linux x86_64 | 自解压安装器：交互式询问安装目录，或 `--dir <目录>` 指定（默认 `~/.local/share/DaHuangXing-RS`）；安装桌面菜单项、`~/.local/bin/dahuangxing-rs` 软链接与 `uninstall.sh` |
| `DaHuangXing-RS-v0.2.0-linux-x86_64.tar.gz` | Linux x86_64 | 免安装压缩包（解压后运行 `DaHuangXing-RS/DaHuangXing-RS.x86_64`） |
| `SHA256SUMS.txt` | 全部 | 各产物的 SHA-256 校验值 |

**不提供**：Web（Wasm）—— `godot` crate 0.5.6 不支持 WebAssembly 导出，游戏依赖 GDExtension，故不发布 Web 包；macOS —— 未构建/未签名。

## 2. 安装说明

### Windows
1. 运行 `DaHuangXing-RS-v0.2.0-windows-x86_64-setup.exe`。
2. 欢迎页 → 「下一步」→ **选择安装位置**（可点「浏览」指定任意目录）→ 「安装」→ 「完成」（可勾选立即运行）。
3. 卸载：开始菜单 `DaHuangXing-RS` 文件夹中的「卸载 凡人问仙录·大荒行」，或 Windows 设置 → 应用。
4. 静默安装（自动化）：`setup.exe /S /D=C:\Games\DaHuangXing-RS`（`/D=` 必须位于最后且不加引号）。

安装目录结构：
```
<安装目录>/
  DaHuangXing-RS.exe      游戏可执行文件（内嵌 PCK）
  dhx_godot.dll           GDExtension 桥接库（Rust 权威核心）
  data/*.toml             内容定义（必须与 exe 同级，缺失会启动失败并提示）
  README.txt              玩家说明（操作键位/快速上手/已知限制）
  THIRD_PARTY_NOTICES.txt 第三方组件与素材声明
  Uninstall.exe           卸载程序
```

### Linux
```bash
# 交互式：询问安装目录
bash DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh
# 指定目录（非交互）
bash DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh --dir /opt/DaHuangXing-RS --yes
# 或指定到用户目录（支持 ~ 展开）
bash DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh --dir ~/Games/DaHuangXing-RS --yes
```
安装器会写入：`DaHuangXing-RS.x86_64`、`libdhx_godot.so`、`data/*.toml`、`README.txt`、`THIRD_PARTY_NOTICES.txt`、`uninstall.sh`，并创建 `~/.local/share/applications/dahuangxing-rs.desktop` 与 `~/.local/bin/dahuangxing-rs` 软链接。安装完成后自动执行一次无头自检（`--headless -- --selftest`）；设置 `DHX_SKIP_SELFTEST=1` 可跳过。卸载执行 `<安装目录>/uninstall.sh`。

免安装：`tar xzf DaHuangXing-RS-v0.2.0-linux-x86_64.tar.gz` 后运行 `DaHuangXing-RS/DaHuangXing-RS.x86_64`（需保持 `libdhx_godot.so` 与 `data/` 同目录）。

运行依赖（Linux）：X11/Wayland 桌面与 OpenGL 3.3 驱动；无头自检只需基础 glibc 运行库。

### 无头自检
```bash
DaHuangXing-RS.exe --headless -- --selftest          # Windows
./DaHuangXing-RS.x86_64 --headless -- --selftest     # Linux
# 期望输出：DHX_SELFTEST_OK digest=… map=map.shidengdu hp=340 tick=0 generation=1
```
自检覆盖：GDExtension 加载、内容定义读取与校验（digest 一致）、建局、存档写入、读档往返；临时存档目录在自检结束后删除。

## 3. 构建发行包（可复现）

```powershell
# 前置（一次性）：
#   tools/godot/Godot_v4.7.2-stable_win64*.exe      （便携版 Godot 4.7.2）
#   %APPDATA%\Godot\export_templates\4.7.2.stable\   （Godot 4.7.2 导出模板：windows_release_x86_64.exe、windows_release_x86_64_console.exe、linux_release.x86_64、version.txt）
#   tools/nsis/nsis-3.11/makensis.exe               （便携版 NSIS 3.11）
#   WSL Ubuntu-24.04 内 cargo（构建 Linux 版 libdhx_godot.so）

.\scripts\build_release.ps1      # 同步数据 → 构建扩展 → WSL 构建 Linux .so → Godot 导出 Win/Linux → package_release.py → 两个导出版自检
```

脚本职责：
- `godot/export_presets.cfg`：两个预设「Windows Desktop」「Linux」（`all_resources`、排除 `tests/*`、`embed_pck=true`、`modify_resources=false`）。
- `scripts/package_release.py`：组装 `dist/stage/{windows,linux}` → 调 `makensis` 生成 Windows 安装包 → 生成 Linux tar.gz 与自解压安装器（header + tar.gz）→ `SHA256SUMS.txt`。
- `installers/windows/DaHuangXing-RS.nsi`：NSIS 脚本（MUI2 中文/英文，`MUI_PAGE_DIRECTORY` 目录选择页，`InstallDirRegKey` 记住上次目录，`RequestExecutionLevel user`，开始菜单/桌面快捷方式，卸载程序与 HKCU 卸载注册项）。
- `installers/linux/installer_header.sh`：Linux 安装器脚本头（参数解析、目录询问、`tail -c` 提取附加 tar.gz、桌面项/软链接/卸载脚本、无头自检）。
- `installers/README-release.txt`、`installers/THIRD_PARTY_NOTICES.txt`：随包文档。

## 4. 发布到 GitHub（本次执行的步骤）

```bash
GH=E:/Code/rust/.tools/gh/bin/gh.exe
git push origin main
$GH release create v0.2.0 dist/release/DaHuangXing-RS-v0.2.0-windows-x86_64-setup.exe \
  dist/release/DaHuangXing-RS-v0.2.0-linux-x86_64-installer.sh \
  dist/release/DaHuangXing-RS-v0.2.0-linux-x86_64.tar.gz \
  dist/release/SHA256SUMS.txt \
  --title "v0.2.0 — M3 修炼与突破" --notes-file docs/RELEASE_NOTES_v0.2.0.md
```

## 5. 验证记录（2026-12-19）

| 产物 | 验证 | 结果 |
|---|---|---|
| Windows 导出（`dist/windows/DaHuangXing-RS.exe` + `dhx_godot.dll` + `data/`） | `--headless -- --selftest` | `DHX_SELFTEST_OK`，exit 0 |
| Windows 安装包（NSIS） | 静默安装到自定义目录 `/D=E:\…\.staging\win-install-test` | 文件齐全（exe/dll/data/README/NOTICES/Uninstall.exe），开始菜单与桌面快捷方式已创建，注册表项已写入 |
| 已安装的 Windows 程序 | `DaHuangXing-RS.exe --headless -- --selftest` | `DHX_SELFTEST_OK` |
| Windows 卸载程序 | `Uninstall.exe /S` | 安装目录、快捷方式、`HKCU\Software\DaHuangXing-RS` 与卸载注册项全部移除，无残留进程 |
| Linux 导出（`DaHuangXing-RS.x86_64` + `libdhx_godot.so` + `data/`，由 WSL 内 `cargo build --release --locked` 构建 `.so`） | WSL Ubuntu-24.04 `--headless -- --selftest` | `DHX_SELFTEST_OK`，exit 0（Godot 4.7.2 + godot-rust API v4.7 运行时加载成功） |
| Linux 安装器 | WSL 内 `--dir /tmp/dhx-install-test --yes` 与 `--dir ~/dhx-tilde-test --yes` | 安装文件齐全、桌面项与软链接已创建、安装后自检通过；`uninstall.sh` 清理干净 |
| Linux 免安装 tar.gz | WSL 内解压后运行 | 文件齐全（selftest 同导出目录，已验证） |
| **v0.2.0 重验** | Windows 安装包静默安装到 `.staging/win-install-v2` → 自检 `DHX_SELFTEST_OK`（digest `7d7130ca…`）→ 卸载清理；Linux 安装器 `--dir /tmp/dhx-v2 --yes` → 安装后自检 `DHX_SELFTEST_OK` → `uninstall.sh` 清理；导出版 selftest 均通过 | 通过（2026-12-19，v0.2.0 产物） |

**未验证**：Linux 桌面图形环境下的实际画面渲染与输入（WSL 无桌面会话，只做了无头验证）；Windows 安装向导的交互式界面（使用静默安装验证了同一脚本的安装/卸载逻辑）；代码签名（未签名，Windows SmartScreen 可能提示"未知发布者"）。

## 6. 许可与再分发

- 发行包**不包含** Pixel_Poem《2D Pixel Dungeon Asset Pack》（许可禁止再分发；已移出 `godot/` 并加入 `.gitignore`）。
- 包含 Pixel Frog《Pixel Adventure 1/2》（CC0 1.0）的怪物序列帧作为原型占位；见 `THIRD_PARTY_NOTICES.txt` 与 `docs/ASSETS.md`。
- Godot Engine 4.7.2（MIT）与 godot-rust 0.5.6（MPL-2.0）按其许可分发。