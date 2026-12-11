# Build the Rust extension and copy it where the Godot project expects it.
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build --release -p era-shift-godot
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force godot\bin | Out-Null
Copy-Item target\release\era_shift_godot.dll godot\bin\ -Force
Write-Host "Built. Run with:  godot --path godot"
