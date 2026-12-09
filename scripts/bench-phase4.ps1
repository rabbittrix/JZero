# Phase 4 JSP migrator checks.
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot\..

Write-Host "=== Phase 4 integration (JSP demo tree) ===" -ForegroundColor Cyan
cargo test -p jzero-workspace-tests --test jsp_migration_demo

Write-Host ""
Write-Host "=== Sample JSON report (welcome.jsp) ===" -ForegroundColor Cyan
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo/welcome.jsp --json

Write-Host ""
Write-Host "Emit Java skeletons:" -ForegroundColor Yellow
Write-Host "  cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo/welcome.jsp --emit-dir examples/jsp-migration-demo/generated"