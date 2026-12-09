# Phase 2 allocation benchmark (native bump vs Rust Vec).
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot\..

Write-Host "=== jzero-arena (BumpRegion) ===" -ForegroundColor Cyan
cargo bench -p jzero-aot-arena -- --quick

Write-Host ""
Write-Host "Compare with JVM (optional): run a Java microbench that allocates 1024 int[] per request." -ForegroundColor Yellow
Write-Host "Target from ROADMAP: 10x fewer allocator calls vs heap-heavy JVM for arena-shaped workloads." -ForegroundColor Yellow