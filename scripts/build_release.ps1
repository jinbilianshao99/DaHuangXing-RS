# 构建发行包：Godot 导出（Windows/Linux）→ 组装 → NSIS 安装包 / Linux 安装器 → SHA256。
# 前置：
#   tools/godot/Godot_v4.7.2-stable_win64_console.exe      （便携版 Godot）
#   %APPDATA%\Godot\export_templates\4.7.2.stable\         （windows_release_x86_64.exe / linux_release.x86_64）
#   tools/nsis/nsis-3.11/makensis.exe                       （便携版 NSIS）
#   WSL Ubuntu-24.04 内可用的 cargo（用于构建 Linux 版 libdhx_godot.so）
param(
    [switch]$SkipLinuxBuild,
    [switch]$SkipWindowsExport,
    [switch]$SkipLinuxExport
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    $godot = Join-Path $root "tools\godot\Godot_v4.7.2-stable_win64_console.exe"
    if (-not (Test-Path $godot)) { throw "Godot portable not found: $godot" }
    New-Item -ItemType Directory -Force -Path (Join-Path $root "dist\windows"), (Join-Path $root "dist\linux") | Out-Null

    & (Join-Path $PSScriptRoot "sync_data.ps1")
    & (Join-Path $PSScriptRoot "build_extension.ps1") -Release

    if (-not $SkipLinuxBuild) {
        Write-Host "== building Linux libdhx_godot.so in WSL =="
        wsl.exe -d Ubuntu-24.04 --cd $root -- bash -lc "cargo build -p dhx-godot --release --locked"
        if ($LASTEXITCODE -ne 0) { throw "WSL cargo build failed" }
        Copy-Item (Join-Path $root "target\release\libdhx_godot.so") (Join-Path $root "godot\extensions\bin\libdhx_godot.so") -Force
    }

    & $godot --headless --path (Join-Path $root "godot") --import | Out-Null

    if ($LASTEXITCODE -ne 0) { throw "Godot import failed" }
    if (-not $SkipWindowsExport) {
        Write-Host "== exporting Windows =="
        & $godot --headless --path (Join-Path $root "godot") --export-release "Windows Desktop" (Join-Path $root "dist\windows\DaHuangXing-RS.exe")
        if ($LASTEXITCODE -ne 0) { throw "Windows export failed" }
    }
    if (-not $SkipLinuxExport) {
        Write-Host "== exporting Linux =="
        & $godot --headless --path (Join-Path $root "godot") --export-release "Linux" (Join-Path $root "dist\linux\DaHuangXing-RS.x86_64")
        if ($LASTEXITCODE -ne 0) { throw "Linux export failed" }
    }

    foreach ($platform in "windows", "linux") {
        New-Item -ItemType Directory -Force -Path (Join-Path $root "dist/$platform/data") | Out-Null
    }
    Copy-Item (Join-Path $root "data\*.toml") (Join-Path $root "dist\windows\data") -Force
    Copy-Item (Join-Path $root "data\*.toml") (Join-Path $root "dist\linux\data") -Force

    Write-Host "== exported-build selftests =="
    $winSelf = & (Join-Path $root "dist\windows\DaHuangXing-RS.exe") --headless -- --selftest 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0 -or $winSelf -notmatch "DHX_SELFTEST_OK") { throw "Windows exported build selftest failed: $winSelf" }
    Write-Host "  Windows exported selftest OK"
    $linSelf = wsl.exe -d Ubuntu-24.04 --cd (Join-Path $root "dist/linux") -- bash -lc "chmod +x DaHuangXing-RS.x86_64 && ./DaHuangXing-RS.x86_64 --headless -- --selftest" | Out-String
    if ($LASTEXITCODE -ne 0 -or $linSelf -notmatch "DHX_SELFTEST_OK") { throw "Linux exported build selftest failed: $linSelf" }
    Write-Host "  Linux exported selftest OK"
    Write-Host "== packaging installers =="
    python (Join-Path $PSScriptRoot "package_release.py")
    if ($LASTEXITCODE -ne 0) { throw "package_release.py failed" }

    Write-Host "RELEASE ARTIFACTS READY in dist\release"
} finally { Pop-Location }
