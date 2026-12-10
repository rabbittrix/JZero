# Rebuild after rust-toolchain.toml changes (proc-macro / IDE ABI).
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo clean
    cargo check -p jzero-aot-parser --locked
    cargo check --workspace --locked
    Write-Host "Restart rust-analyzer in the editor (Command Palette -> Rust Analyzer: Restart Server)."
} finally {
    Pop-Location
}