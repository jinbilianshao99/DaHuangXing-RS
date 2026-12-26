# 发行与安装（RELEASE）
## 0.10.0 宗门往来（2026-12-26，最新发布）

[GitHub Release 下载](https://github.com/jinbilianshao99/DaHuangXing-RS/releases/tag/v0.10.0)。Windows 双击 `dist/release/DaHuangXing-RS-v0.10.0-windows-x86_64-setup.exe`；Linux 解压同目录 tar.gz，或执行：

```bash
bash dist/release/DaHuangXing-RS-v0.10.0-linux-x86_64-installer.sh --dir "$HOME/Games/DaHuangXing-RS" --yes
```

### 本地产物与校验

| 文件 | 字节数 | SHA-256 |
|---|---:|---|
| `DaHuangXing-RS-v0.10.0-windows-x86_64-setup.exe` | 33,977,001 | `1948a171a18a4ea11c73c25352cab5783444b408e71d8ee9630cd32ed3389a1c` |
| `DaHuangXing-RS-v0.10.0-linux-x86_64-installer.sh` | 35,901,676 | `3eab408a4e7a85fa0fe10dcef37a6afb38af1ce33233c80ed36bd52cf168c81b` |
| `DaHuangXing-RS-v0.10.0-linux-x86_64.tar.gz` | 35,897,240 | `38d4bc1bb4f4877ee4fd9abc65a929246f113778f233cbbba355de6c66670071` |

`SHA256SUMS.txt` 只列当前 v0.10.0 三项；`Get-FileHash` 逐项复核一致。NSIS 脚本前三字节为 `EF BB BF`，tar 含 12 项（可执行文件、桥接库、8 个 data TOML、README、NOTICES），无 tests/ 或 dungeon/。

### 本轮验证

- `scripts/check.ps1` 退出码 0，`ALL CHECKS PASSED`，日志脚本错误 0，见 `artifacts/v0100_check.log`；Rust 148 项、桥接冒烟 36 项。
- `ui_smoke.gd` 110 PASS / 0 failed；窗口 `e2e_play.gd` 101 PASS / 0 FAIL / 42 截图（含宗门往来页），见 `docs/TEST_REPORT.md`。
- `scripts/build_release.ps1` 退出码 0；Windows/Linux 导出版均输出 `DHX_SELFTEST_OK`（digest `f4df3f18…d68d`），见 `artifacts/v0100_release.log`。
- WSL Ubuntu-24.04 使用隔离目录 `/tmp/dhx-v0100-final` 安装 v0.10.0：安装器自动自检通过，安装版再次独立自检输出 `DHX_SELFTEST_OK`，README/NOTICES 含 v0.10.0；`uninstall.sh` 后目录不存在。`LINUX_V0100_UNINSTALL_OK`，WSL 退出码 0。
- 未实际运行 Windows 安装向导，避免改动现有安装与注册表；Windows 导出版自检覆盖同包内容。未执行 cargo audit/deny/Miri。
- 本版同时包含未单独发布的 v0.9.0 开发版全部内容（四宗扩图、职级、差事出勤等）；下方 v0.9.0 记录保留为历史。

## 0.9.0 宗门风云（开发版记录，未单独发布）

[GitHub Release 下载](https://github.com/jinbilianshao99/DaHuangXing-RS/releases/tag/v0.9.0)（远端发布状态以仓库发布页为准）。Windows 双击 `dist/release/DaHuangXing-RS-v0.9.0-windows-x86_64-setup.exe`；Linux 解压同目录 tar.gz，或执行：

```bash
bash dist/release/DaHuangXing-RS-v0.9.0-linux-x86_64-installer.sh --dir "$HOME/Games/DaHuangXing-RS" --yes
```

### 本地产物与校验

| 文件 | 字节数 | SHA-256 |
|---|---:|---|
| `DaHuangXing-RS-v0.9.0-windows-x86_64-setup.exe` | 33,915,499 | `cef4bbb914ea8f528f20f2a50bed80cee62f6d1ba105fc35559ec91d9bd25e45` |
| `DaHuangXing-RS-v0.9.0-linux-x86_64-installer.sh` | 35,868,253 | `4dc7c846be725f04967dee9eaf7eec4d8062d4c48e48a5db3d506aaedcae8042` |
| `DaHuangXing-RS-v0.9.0-linux-x86_64.tar.gz` | 35,863,823 | `302cecb1458d765ccb04b0895d0dc0b133cdd09dd90f2acedaf3fdae04372ac3` |

`SHA256SUMS.txt` 只列当前 v0.9.0 三项；本机 `Get-FileHash` 逐项复核均 True。NSIS 脚本前三字节为 `EF BB BF`，tar 含 12 项（可执行文件、桥接库、8 个 data TOML、README、NOTICES），无 tests/ 或 dungeon/。

### 本轮验证

- `scripts/build_release.ps1` 退出码0；Windows/Linux 导出版均输出 `DHX_SELFTEST_OK`，见 `v092_release.log`。
- WSL Ubuntu-24.04 使用显式临时目录 `/tmp/dhx-v092-final` 安装含四宗外交、差事出勤与使者改动的 v0.9.0；安装器自动自检通过，安装版再次独立自检输出 `digest=f4df3f1817dffd0723a41c968cf1ed90a28fb55fbb0dcc805d6f189f2f2bd68d map=map.shidengdu hp=340 tick=0 generation=1`，README/NOTICES 含 v0.9.0；`uninstall.sh` 后目录不存在，`LINUX_V092_UNINSTALL_OK`。
- 本轮 `SHA256SUMS.txt` 与三项 `Get-FileHash` 实测一致；NSIS BOM `EF BB BF`。`data/` 摘要已随外交工作树的内容调整变为 `f4df3f18…d68d`，夹具 hash `99668b0c…2b09`。
- 未实际安装 Windows NSIS 包，避免改动当前用户注册表与快捷方式；Windows 导出程序自检已覆盖同包内容。
- 详细测试见 [TEST_REPORT.md](TEST_REPORT.md)。未执行 cargo audit/deny/Miri。

## 0.8.0 · 雾汀问道

[GitHub Release 下载](https://github.com/jinbilianshao99/DaHuangXing-RS/releases/tag/v0.8.0)。Windows 双击 dist/release/DaHuangXing-RS-v0.8.0-windows-x86_64-setup.exe。无需安装可从 dist/windows 直接运行 DaHuangXing-RS.exe，保留相邻的桥接库和 data 目录。

Linux 可解压同目录的 tar.gz，或执行以下安装命令。

```bash
bash dist/release/DaHuangXing-RS-v0.8.0-linux-x86_64-installer.sh --dir "$HOME/Games/DaHuangXing-RS" --yes
```

Windows 构建入口为 scripts/build_release.ps1。当前流程先对 Windows、Linux 导出目录运行 --headless -- --selftest，检查素材、村账、分院、存读档，再打包并写 SHA256SUMS.txt。WSL 使用 Ubuntu-24.04，工作目录来自项目根目录。若使用 -SkipLinuxBuild，需先将本次 Linux 动态库复制到 godot/extensions/bin 并核对摘要。

当前内容摘要为 be6553d736799e434c3959579cc2db72a81ee41b2b5d130d107d7d65925c92cf。打包文件与测试范围见 [本轮测试报告](TEST_REPORT.md)。

三个安装与归档文件已用 sha256sum -c SHA256SUMS.txt 复核通过。Windows 执行了导出程序自检，Linux 在 WSL 的临时目录完成安装及自检。

## 以下为 0.7.0 历史记录

> 版本 **0.7.0「功法熟练度：五档成长与实战温养」**｜2026-12-19｜项目：<https://github.com/jinbilianshao99/DaHuangXing-RS>
> **发布状态**：只在本地构建并验证安装包，**未提交、未推送、未上传 GitHub Release**；公开发布须用户单独授权。历史产物仍在 `dist/release/`，当前 `SHA256SUMS.txt` 只列 v0.7.0。

## 1. v0.7.0 本地产物（`dist/release/`）

| 文件 | 平台 | 字节数 | SHA-256 |
|---|---|---:|---|
| `DaHuangXing-RS-v0.7.0-windows-x86_64-setup.exe` | Windows x86_64 | 28,817,991 | `c11bb425ed0f3338d297cb7ae16966982c724972d518e593fa748ad8f70b6c37` |
| `DaHuangXing-RS-v0.7.0-linux-x86_64-installer.sh` | Linux x86_64 | 30,748,615 | `c2d725c565601f940cb0f48a10b035e10d8578acbba43ba7337f8741d088655f` |
| `DaHuangXing-RS-v0.7.0-linux-x86_64.tar.gz` | Linux x86_64 | 30,744,152 | `087e11d8e03db526b80fb2a7d453052d5c340a32228fa1955e02537f814168aa` |
| `SHA256SUMS.txt` | 校验 | 338 | 仅列当前 v0.7.0 三个产物 |

- Windows：NSIS 3.11 Unicode，可指定安装目录、开始菜单/桌面快捷方式、卸载程序，无需管理员权限；`.nsi` 前三字节实测 `EF BB BF`。
- Linux：自解压安装器与免安装 tar.gz；安装器创建桌面项、`~/.local/bin/dahuangxing-rs`、`uninstall.sh`。仅无头自检，不宣称桌面图形已验证。
- 不提供 Web/macOS 包。安装目录含可执行文件（内嵌PCK）、桥接库、`data/*.toml`（8个）、README、NOTICES、卸载程序。

## 2. 安装与自检

```powershell
# Windows 向导运行；静默（/D= 最后且路径不加引号）
setup.exe /S /D=C:\Games\DaHuangXing-RS
<安装目录>\DaHuangXing-RS.exe --headless -- --selftest
<安装目录>\Uninstall.exe /S
```
```bash
bash DaHuangXing-RS-v0.7.0-linux-x86_64-installer.sh --dir ~/Games/DaHuangXing-RS --yes
~/Games/DaHuangXing-RS/uninstall.sh
# 期望：DHX_SELFTEST_OK digest=9a09f3a5f252b7bcd1631649090cdc3fa7f9768c348ba3370bdb4787921dacf0 map=map.shidengdu hp=340 tick=0 generation=1
```
自检覆盖 GDExtension 加载、8个TOML读取校验（含功法熟练度配置）、建局、存档写入与读档。新角色未修功法，hp340与基线一致。

## 3. 构建（可复现）

前置：便携Godot4.7.2、匹配导出模板、便携NSIS3.11、WSL Ubuntu-24.04 Rust1.100.1。
```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\build_release.ps1
# 同步数据 → release扩展 → WSL libdhx_godot.so → Godot导出Windows/Linux → NSIS/tar/安装器/SHA256 → 两导出版自检
```
`godot/export_presets.cfg`版本字段0.7.0.0；`package_release.py` VERSION0.7.0；安装器README/NOTICES已更新v0.7.0熟练度说明；`build_release.ps1`实跑退出0。运行门禁/打包时不要让Godot窗口占用 `godot/extensions/bin/dhx_godot.dll`，否则扩展复制会被Windows拒绝。

## 4. 当次验证（2026-12-19 23:57–23:59，v0.7.0）

| 验证 | 实测结果 |
|---|---|
| 发布构建 | `scripts/build_release.ps1` 后台作业退出码0，`artifacts/v070_release_build.log`；`RELEASE ARTIFACTS READY in dist\release`；WSL重建Linux扩展；Windows/Linux导出成功 |
| 导出版自检 | `Windows exported selftest OK`、`Linux exported selftest OK` |
| Windows安装包 | 静默安装到新目录 `.staging\win-install-v7-final`，installer_exit=0；安装版自检 `DHX_SELFTEST_OK digest=9a09f3a5…acf0 map=map.shidengdu hp=340 tick=0 generation=1`；README/NOTICES为v0.7.0且README含功法熟练度说明；`Uninstall.exe /S` exit0，目录不存在 |
| Linux安装器 | WSL `--dir /tmp/dhx-v7-final --yes` exit0自动`DHX_SELFTEST_OK`；安装版再次自检输出同一digest；README/NOTICES含v0.7.0；`uninstall.sh`后目录不存在，`LINUX_V7_UNINSTALL_OK`，WSL退出0 |
| tar.gz | 12项：可执行文件、libdhx_godot.so、8个data/*.toml（含更新后的techniques.toml）、README、NOTICES；无tests/或dungeon/ |
| 校验和 | `Get-FileHash`逐项核对 `SHA256SUMS.txt` 三行均True，见§1 |

**未验证**：Linux桌面图形；Windows安装向导人工交互（验证同一静默脚本）；代码签名（未签名，SmartScreen可能提示）；GitHub上传；真实窗口长时打坐升档/人工目视手感（见TEST_REPORT）。

## 5. 许可

发行包不含Pixel_Poem《2D Pixel Dungeon Asset Pack》（禁止再分发）；`dungeon/`不在工作树/导出包。含Pixel Frog《Pixel Adventure 1/2》（CC0 1.0）怪物序列帧作原型占位并随附 `THIRD_PARTY_NOTICES.txt`；工坊、异兽、熟练度等新增表现均为原创程序化/文字界面，无新第三方素材。Godot Engine（MIT）与godot-rust（MPL-2.0）按其许可分发；详见 [ASSETS.md](ASSETS.md)。
