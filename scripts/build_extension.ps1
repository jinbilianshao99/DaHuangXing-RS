# Build the dhx-godot cdylib and copy it into the Godot project's extension folder.
param([switch]$Release)
# Native cargo writes progress to stderr; check its exit code instead of treating stderr as fatal.
$ErrorActionPreference = "Continue"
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
    if (Test-Path $dll) {
        $installed = Join-Path $dst "dhx_godot.dll"
        if ((Test-Path $installed) -and (Get-FileHash $installed).Hash -eq (Get-FileHash $dll).Hash) {
            Write-Host "dhx_godot.dll already current ($profile)"
        } else {
            Copy-Item $dll $installed -Force -ErrorAction Stop
            Write-Host "copied dhx_godot.dll ($profile)"
        }
    }
    elseif (Test-Path $so) { Copy-Item $so (Join-Path $dst "libdhx_godot.so") -Force -ErrorAction Stop; Write-Host "copied libdhx_godot.so ($profile)" }
    else { throw "built library not found in target\$profile" }
} finally { Pop-Location }
