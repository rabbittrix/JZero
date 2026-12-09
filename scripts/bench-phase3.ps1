# Phase 3: SIMD + Cranelift tuning benchmarks.
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot\..

Write-Host "=== Phase 3 integration (AOT SIMD sum) ===" -ForegroundColor Cyan
cargo test -p jzero-workspace-tests --test phase3_demo

Write-Host ""
Write-Host "=== Reference sum throughput (Criterion) ===" -ForegroundColor Cyan
cargo bench -p jzero-aot-codegen --bench phase3_sum_bench -- --quick

Write-Host ""
Write-Host "ROADMAP target: JZero AOT vectorSum within 10% of hand-written Rust on the same host." -ForegroundColor Yellow
Write-Host "Compile the demo for manual timing: jzero compile examples/phase3-demo/Phase3SumBench.java -o phase3-sum.exe" -ForegroundColor Yellow