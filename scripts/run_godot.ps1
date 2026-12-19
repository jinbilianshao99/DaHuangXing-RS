# Launch the game with the portable Godot 4.7.2 (windowed).
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$godot = Join-Path $root "tools\godot\Godot_v4.7.2-stable_win64.exe"
if (-not (Test-Path $godot)) { throw "Godot portable not found at $godot" }
& $godot --path (Join-Path $root "godot")
