# Phase 6 — LSP + IDE integration smoke
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "== jzero-aot-lsp unit tests =="
cargo test -p jzero-aot-lsp

Write-Host "== workspace Phase 6 integration =="
cargo test -p jzero-workspace-tests phase6_lsp

Write-Host "== release LSP binary =="
cargo build -p jzero-aot-lsp --release
$bin = Join-Path $Root "target\release\jzero-aot-lsp.exe"
if (-not (Test-Path $bin)) {
    $bin = Join-Path $Root "target\release\jzero-aot-lsp"
}
Write-Host "LSP server: $bin (stdio JSON-RPC)"

Write-Host "Phase 6 bench script finished."