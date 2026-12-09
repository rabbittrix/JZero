# Phase 8 — hot reload dylib, SBOM, enterprise manifest, observability
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $false
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

Write-Host "== jzero-aot-enterprise =="
cargo test -p jzero-aot-enterprise

Write-Host "== jzero-aot-runtime (metrics + hot reload types) =="
cargo test -p jzero-aot-runtime

Write-Host "== workspace Phase 8 integration =="
cargo test -p jzero-workspace-tests phase8_

Write-Host "== CLI sbom + shared compile =="
$dll = Join-Path $env:TEMP "jzero-reload-smoke.dll"
cargo run -p jzero-aot-cli --release -- sbom examples/phase8-demo/ReloadSmoke.java | Out-Null
cargo run -p jzero-aot-cli --release -- compile examples/phase8-demo/ReloadSmoke.java `
  --library --shared -o $dll --emit-sbom --emit-manifest
$stem = Join-Path (Split-Path $dll) ([System.IO.Path]::GetFileNameWithoutExtension($dll))
$sbom = "$stem.jzero-sbom.json"
$bad = "$stem.jzero-enterprise.json"
if (-not (Test-Path $dll)) { throw "missing dylib: $dll" }
if (-not (Test-Path $sbom)) { throw "missing sbom: $sbom" }
if (-not (Test-Path $bad)) { throw "missing manifest: $bad" }

Write-Host "== metrics snapshot =="
cargo run -p jzero-aot-cli --release -- metrics

Write-Host "Phase 8 bench script finished."