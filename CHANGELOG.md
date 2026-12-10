# Changelog

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.1] - 2026-12-10

### Added

- **Phase C.1 — zero-copy kernel:** View IR, host/arena `OwnerType`, bounds elimination in the optimizer, Cranelift codegen for views, `zero_copy_kernel` integration test
- **Phase C.2 — host-owned buffers:** Kafka/network slice lowering, `LifetimeEscapeError` / `HostBufferCopyForbidden`, `zero_copy_kafka` test, [docs/PROOF_OF_ZERO_COPY.md](docs/PROOF_OF_ZERO_COPY.md)
- **Phase B.1** scheduler/arena integration and related CONTRACT pipeline work
- Workspace `jzero-benchmarks` harness (not published to crates.io), Java HotSpot baselines, [docs/BENCHMARK_RESULTS.md](docs/BENCHMARK_RESULTS.md)

### Changed

- CI/toolchain: Rust **1.88** via `rust-toolchain.toml`, locked CI builds, `encoding_rs` pin

### Publish

- `jzero-aot-*` **0.2.1** on [crates.io](https://crates.io/search?q=jzero-aot)

## [0.2.0] - 2025-12-09

**Honest status:** Early production for the [CONTRACT](CONTRACT.md) Java subset—strong beta for pilots, JSP extraction, and internal native hot paths. **Not** a universal JVM or Spring Boot drop-in replacement.

### Added

- **AOT pipeline:** lexer → parser → AST → type-check → IR → Cranelift codegen → object file → linked native binary
- End-to-end CONTRACT subset (phases 1–8): arenas, `@ZeroCopy`, SIMD, library / shared libs, LTO / PGO hooks
- **JSP migrator:** business-logic extraction (`jzero jsp`, `jzero-aot-jsp-migrator`)
- **LSP:** `jzero-aot-lsp` + VS Code / Cursor extension ([`editors/vscode-jzero/`](editors/vscode-jzero/))
- **Dev / ops:** `jzero watch`, enterprise sidecars (SBOM, manifest, audit), `jzero verify`
- **Publish:** `jzero-aot-*` **0.2.0** on [crates.io](https://crates.io/search?q=jzero-aot)
- Verification and enterprise hooks: `jzero verify`, SBOM/manifest/audit (`jzero-aot-verify`, `jzero-aot-enterprise`)
- Shared libraries and `jzero watch` for dev reload; runtime `HotReloadSlot`
- CLI: `verify`, `watch`, `sbom`, `metrics`; compile flags `--shared`, `--emit-sbom`, `--emit-manifest`, `--audit-log`, `--trace-json`, LTO/PGO
- GitHub Actions CI and release workflows; [docs/INSTALL.md](docs/INSTALL.md)
- Integration tests and bench scripts through `bench-phase8.ps1`

## [0.1.0] - 2025-12-09

### Added

- Initial JZero compiler workspace and crate scaffolding
- Phase 1 Java subset lexer, parser, type check, IR lowering, and Cranelift codegen
- CLI `compile` command
- Project documentation (README, ARCHITECTURE, CONTRACT, ROADMAP, CONTRIBUTING)
- Example Hello World Java source