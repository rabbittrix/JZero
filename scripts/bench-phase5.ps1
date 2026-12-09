# Phase 5 — runtime (I/O backend, payload views, HTTP helpers, AOT host link)
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "== jzero-aot-runtime unit tests =="
cargo test -p jzero-aot-runtime

Write-Host "== workspace Phase 5 integration =="
cargo test -p jzero-workspace-tests phase5_runtime

Write-Host "== compile IngestScoring object (library mode) =="
$obj = Join-Path $env:TEMP "jzero-ingest-scoring.obj"
cargo run -p jzero-aot-cli --release -- compile `
  examples/kafka-consumer/java/IngestScoring.java `
  --library --object $obj `
  -o (Join-Path $env:TEMP "jzero-ingest-unused.exe")
if (-not (Test-Path $obj)) { throw "missing $obj" }
Write-Host "object -> $obj"

Write-Host "== optional: kafka ingest-demo match (needs CMake + rdkafka) =="
$hostDir = Join-Path $Root "examples/kafka-consumer/host"
if (Get-Command cmake -ErrorAction SilentlyContinue) {
  Push-Location $hostDir
  try {
    cargo run --release -- match
  } finally {
    Pop-Location
  }
} else {
  Write-Host "cmake not found — skipped ingest-demo match"
}

Write-Host "Phase 5 bench script finished."