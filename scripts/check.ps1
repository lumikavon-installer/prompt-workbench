$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
function Check-Exit { if ($LASTEXITCODE -ne 0) { throw "Command failed: $LASTEXITCODE" } }
cargo fmt --all -- --check; Check-Exit
npm --prefix ui ci; Check-Exit
npm --prefix ui test; Check-Exit
npm --prefix ui run build; Check-Exit
cargo clippy --locked --workspace --all-targets -- -D warnings; Check-Exit
cargo test --locked --workspace; Check-Exit
cargo check --locked -p prompt-workbench; Check-Exit
