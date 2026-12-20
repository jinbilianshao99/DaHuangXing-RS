# Quality gate: format, check, clippy, tests, release build, extension, headless smoke.
# Native tools (cargo/godot) write progress to stderr; Windows PowerShell 5 would turn that
# into a terminating NativeCommandError under "Stop", so every native exit code is checked.
$ErrorActionPreference = "Continue"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo fmt --all -- --check; if ($LASTEXITCODE -ne 0) { throw "fmt failed" }
    cargo check --workspace --all-targets --locked; if ($LASTEXITCODE -ne 0) { throw "check failed" }
    cargo clippy --workspace --all-targets --locked -- -D warnings; if ($LASTEXITCODE -ne 0) { throw "clippy failed" }
    cargo test --workspace --locked; if ($LASTEXITCODE -ne 0) { throw "tests failed" }
    cargo build --workspace --release --locked; if ($LASTEXITCODE -ne 0) { throw "release build failed" }
    & (Join-Path $PSScriptRoot "sync_data.ps1"); if (-not $?) { throw "sync data failed" }
    & (Join-Path $PSScriptRoot "build_extension.ps1") -Release; if (-not $?) { throw "extension build failed" }
    $godot = Join-Path $root "tools\godot\Godot_v4.7.2-stable_win64_console.exe"
    if (-not (Test-Path $godot)) { throw "Godot portable not found at $godot (see README)" }
    & $godot --headless --path (Join-Path $root "godot") --import | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "godot import failed" }
    & $godot --headless --path (Join-Path $root "godot") --script res://tests/smoke.gd
    if ($LASTEXITCODE -ne 0) { throw "godot smoke failed" }
    Write-Host "ALL CHECKS PASSED"
} finally { Pop-Location }
