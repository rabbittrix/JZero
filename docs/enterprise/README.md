# Enterprise packaging (Phase 8)

JZero emits machine-readable metadata alongside native artifacts so platform teams can wire SBOM scanners, audit sinks, and observability backends without forking the compiler.

## SBOM

`jzero compile --emit-sbom` writes `<artifact>.jzero-sbom.json` using schema `jzero/sbom/1`. The document lists:

- The compiled service (`primary` component + `pkg:jzero/service/...` PURL)
- Toolchain crates (`jzero-aot-cli`, `jzero-aot-runtime`)
- Runtime ABI revision (`jzero-runtime-abi-N`)

`jzero sbom path/to/Service.java` type-checks the source and prints the same JSON without codegen (useful in CI gates).

## Deployment manifest

`--emit-manifest` writes `<artifact>.jzero-enterprise.json` (`jzero/enterprise/1`) with:

- `sbom_digest_sha256` — ties the manifest to the SBOM snapshot
- `observability` — suggested metric names + `RUST_LOG` tracing env
- `policy` — `allow_hot_reload`, optional `require_verify_sidecar`

Pair with Phase 7 `--emit-verify` when policy requires proof obligations on every build.

## Audit log

Pass `--audit-log enterprise-audit.jsonl` on `compile`, `watch`, or `verify` to append JSONL events (`jzero/audit/1`). Each line records UTC time, actor (`USERNAME` / `USER`), and artifact paths for compliance archives.

## Hot reload operations

1. Compile with `--library --shared` to produce a dylib exporting `ClassName_method` symbols.
2. Host code uses `jzero_runtime::HotReloadSlot` to `reload(path)` and resolve symbols.
3. `jzero watch` polls the source `.java` mtime and rebuilds the dylib; audit events use kind `watch_reload`.

Production case studies (roadmap success signal) typically capture before/after reload latency, `jzero_hot_reload_generation` metrics, and SBOM diffs per deployment — run [`scripts/bench-phase8.ps1`](../../scripts/bench-phase8.ps1) as a smoke template.