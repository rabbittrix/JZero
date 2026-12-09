# Phase 7 — verification reports, LTO link flags
$ErrorActionPreference = "Stop"
# Cargo writes progress to stderr; do not treat that as a terminating error on Windows PowerShell.
$PSNativeCommandUseErrorActionPreference = $false
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "== jzero-aot-verify =="
cargo test -p jzero-aot-verify

Write-Host "== workspace Phase 7 integration =="
cargo test -p jzero-workspace-tests phase7_

Write-Host "== CLI verify JSON (phase1 demo) =="
cargo run -p jzero-aot-cli --release -- verify examples/phase1-demo/Phase1Demo.java --json | Out-Null

Write-Host "== compile with --emit-verify (no LTO required) =="
$out = Join-Path $env:TEMP "jzero-phase7-demo.exe"
cargo run -p jzero-aot-cli --release -- compile examples/phase1-demo/Phase1Demo.java `
  -o $out --emit-verify
$sidecar = [System.IO.Path]::ChangeExtension($out, ".jzero-verify.json")
if (-not (Test-Path $sidecar)) { throw "missing verification sidecar: $sidecar" }

Write-Host "Phase 7 bench script finished."