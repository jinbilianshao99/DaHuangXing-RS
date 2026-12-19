# Build the dhx-godot cdylib and copy it into the Godot project's extension folder.
param([switch]$Release)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if ($Release) { cargo build -p dhx-godot --release --locked } else { cargo build -p dhx-godot --locked }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    $profile = if ($Release) { "release" } else { "debug" }
    $dll = Join-Path $root "target\$profile\dhx_godot.dll"
    $so = Join-Path $root "target\$profile\libdhx_godot.so"
    $dst = Join-Path $root "godot\extensions\bin"
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    if (Test-Path $dll) { Copy-Item $dll (Join-Path $dst "dhx_godot.dll") -Force; Write-Host "copied dhx_godot.dll ($profile)" }
    elseif (Test-Path $so) { Copy-Item $so (Join-Path $dst "libdhx_godot.so") -Force; Write-Host "copied libdhx_godot.so ($profile)" }
    else { throw "built library not found in target\$profile" }
} finally { Pop-Location }
