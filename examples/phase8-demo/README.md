# Phase 8 — hot reload, observability, enterprise

## Shared library + watch

```powershell
$dll = Join-Path $env:TEMP "reload-smoke.dll"
cargo run -p jzero-aot-cli -- compile examples/phase8-demo/ReloadSmoke.java `
  --library --shared -o $dll `
  --emit-sbom --emit-manifest

# Dev loop (recompile when the `.java` file changes):
cargo run -p jzero-aot-cli -- watch examples/phase8-demo/ReloadSmoke.java `
  --library --output $dll
```

Hosts load `ReloadSmoke_smoke` through [`HotReloadSlot`](../../crates/jzero-runtime/src/hot_reload.rs) (`jzero-aot-runtime`).

## Observability

```powershell
$env:RUST_LOG = "jzero_aot=info"
cargo run -p jzero-aot-cli -- compile examples/phase1-demo/Phase1Demo.java -o demo.exe --trace-json trace.jsonl
cargo run -p jzero-aot-cli -- metrics
```

## Enterprise sidecars

| Flag / command | Output |
|----------------|--------|
| `--emit-sbom` | `<output>.jzero-sbom.json` |
| `--emit-manifest` | `<output>.jzero-enterprise.json` |
| `--audit-log <file>` | append JSONL audit events |
| `jzero sbom <file>` | print SBOM without linking |

See [`docs/enterprise/README.md`](../../docs/enterprise/README.md).