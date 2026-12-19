# Quality gate: format, check, clippy, tests, release build, extension, headless smoke.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
    cargo check --workspace --all-targets --locked; if ($LASTEXITCODE -ne 0) { throw "check failed" }
    cargo clippy --workspace --all-targets --locked -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
    cargo test --workspace --locked; if ($LASTEXITCODE -ne 0) { throw "tests failed" }
    cargo build --workspace --release --locked; if ($LASTEXITCODE -ne 0) { throw "release build failed" }
    & (Join-Path $PSScriptRoot "sync_data.ps1")
    & (Join-Path $PSScriptRoot "build_extension.ps1") -Release
    $godot = Join-Path $root "tools\godot\Godot_v4.7.2-stable_win64_console.exe"
    if (-not (Test-Path $godot)) { throw "Godot portable not found at $godot (see README)" }
    & $godot --headless --path (Join-Path $root "godot") --import | Out-Null
    & $godot --headless --path (Join-Path $root "godot") --script res://tests/smoke.gd
    if ($LASTEXITCODE -ne 0) { throw "godot smoke failed" }
    Write-Host "ALL CHECKS PASSED"
} finally { Pop-Location }
