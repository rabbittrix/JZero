# JZero compiler roadmap

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

24-month plan (summary). See `Instructions.md` for full context.

| Phase | Months | Focus | Success signal |
|-------|--------|-------|----------------|
| 1a | 1 | Workspace, lexer/parser, AST, IR, Hello World AOT (bootstrap) | Native binary, compile &lt; 1s |
| 1b | 2–3 | Full [CONTRACT](CONTRACT.md) Java subset through codegen | `examples/phase1-demo` AOT + `cargo test` |
| 1 | 1–3 | Phase 1a + 1b (foundation) | Both signals above |
| 2 | 4–6 | Arena, ownership, escape analysis, buffer views | 10× alloc vs JVM heap (target) |
| 3 | 7–9 | Cranelift tuning, SIMD, benchmarks | Within 10% of hand-written Rust (target) |
| 4 | 10–12 | JSP migrator | 90% logic extraction (target) |
| 5 | 13–15 | Runtime, io_uring/IOCP, Kafka/HTTP | 1M conn / 1GB (target) |
| 6 | 16–18 | LSP, IDE plugins | Parity with Java DX (target) |
| 7 | 19–21 | PGO, LTO, formal verification hooks | Memory safety proofs (target) |
| 8 | 22–24 | Hot reload, observability, enterprise | Production case studies |

**Phase 1a (bootstrap):** done — Hello World AOT, workspace, IR `puts` path.

**Phase 1b (language subset):** done — [`examples/phase1-demo`](examples/phase1-demo/).

**Phase 2 (arena & buffer views):** done (operational) —

| Item | Status |
|------|--------|
| `jzero-arena` `BufferView` / `BumpRegion` + shared array header | ✓ |
| `MemoryPlan`, `jzero check --memory` | ✓ |
| `@ArenaScope` bump alloc in codegen | ✓ |
| `@ZeroCopy int[]` ABI + call-site escape checks | ✓ |
| `JZeroBuffers.addressOfElements` / `bindFromAddress` (external bytes → view, `memcpy`) | ✓ |
| Demos: [`phase2-demo`](examples/phase2-demo/), [`Phase2WireDemo`](examples/phase2-demo/Phase2WireDemo.java) | ✓ |
| Native benches: `cargo bench -p jzero-aot-arena`, [`scripts/bench-phase2.ps1`](scripts/bench-phase2.ps1) | ✓ |

Success metric **10× alloc vs JVM** is a manual comparison — run the bench script and your JVM baseline on the same machine when you need numbers for a report.

**Phase 3 (Cranelift tuning, SIMD, benchmarks):** done (operational) —

| Item | Status |
|------|--------|
| `CodegenOptions` (`opt_level=speed`, SIMD toggle) + Cranelift `ctx.optimize` | ✓ |
| `JZeroSimd.vectorSum(int[])` (4-wide unrolled chunks + scalar tail) | ✓ |
| `new int[length]` zero-filled arena arrays | ✓ |
| Demo: [`phase3-demo`](examples/phase3-demo/Phase3SumBench.java) | ✓ |
| Benches: `cargo bench -p jzero-aot-codegen --bench phase3_sum_bench`, [`scripts/bench-phase3.ps1`](scripts/bench-phase3.ps1) | ✓ |
| CLI: `jzero compile --opt speed\|none --simd` | ✓ |

Success metric **within 10% of hand-written Rust** is a manual comparison — run `bench-phase3.ps1` and compare the AOT binary to the Criterion reference on your host.

**Phase 4 (JSP migrator):** done (operational) —

| Item | Status |
|------|--------|
| Scriptlet / expression / directive tokenizer (UTF-8 safe) | ✓ |
| Static `<%@ include %>` merge + `.jspf` scan | ✓ |
| `logic_extraction_score`, tree JSON (`--scan --json`) | ✓ |
| `--emit-dir` → `*Extracted.java` skeletons | ✓ |
| Demo: [`jsp-migration-demo`](examples/jsp-migration-demo/) + CI test | ✓ |
| Script: [`scripts/bench-phase4.ps1`](scripts/bench-phase4.ps1) | ✓ |

Success metric **90% logic extraction** uses `logic_extraction_score` on the demo tree; run `bench-phase4.ps1` and refine services from emitted Java.

**Phase 5 (Runtime, io_uring/IOCP, Kafka/HTTP):** done (operational) —

| Item | Status |
|------|--------|
| `jzero-aot-runtime`: `I32PayloadView`, `aot_link`, `backend_name` (IOCP / io_uring feature / poll) | ✓ |
| Minimal HTTP/1.1 `listen_once` / `RequestLine` | ✓ |
| CLI `compile --library --object` (no `main` for host link) | ✓ |
| Kafka host links `IngestScoring_score` / `_action` (`host/build.rs`) | ✓ |
| HTTP demo: [`http-demo`](examples/http-demo/) + `HealthService_ping` | ✓ |
| Tests: `phase5_runtime`, `cargo test -p jzero-aot-runtime` | ✓ |
| Script: [`scripts/bench-phase5.ps1`](scripts/bench-phase5.ps1) | ✓ |

Success metric **1M conn / 1GB** is a production sizing target — use your async stack + this runtime’s zero-copy views when you load-test at scale.

**Phase 6 (LSP, IDE plugins):** done (operational) —

| Item | Status |
|------|--------|
| `jzero-aot-lsp` stdio server (tower-lsp) | ✓ |
| Diagnostics (parse + type-check, span-backed when available) | ✓ |
| Hover (`@JZeroService`, `@ZeroCopy`, `@ArenaScope`, stubs) | ✓ |
| Completion (annotations, keywords, `main` snippet) | ✓ |
| Document symbols (class + methods) | ✓ |
| VS Code / Cursor extension [`editors/vscode-jzero`](editors/vscode-jzero/) | ✓ |
| Tests: `phase6_lsp`, `cargo test -p jzero-aot-lsp` | ✓ |
| Script: [`scripts/bench-phase6.ps1`](scripts/bench-phase6.ps1) | ✓ |

Success metric **parity with Java DX** is incremental — JZero LSP complements (does not replace) Red Hat Java for non-JZero code; use both with [`examples/jzero-stubs`](examples/jzero-stubs/) on the classpath.

**Phase 7 (PGO, LTO, formal verification hooks):** done (operational) —

| Item | Status |
|------|--------|
| `LinkOptions` / `link_executable_with` — `--lto thin\|fat`, `--pgo-instrument`, `--pgo-use` | ✓ |
| `jzero-aot-verify` proof-obligation reports + `jzero verify` / `--emit-verify` | ✓ |
| External prover hook doc [`verification/kani`](verification/kani/) | ✓ |
| Demo: [`phase7-demo`](examples/phase7-demo/) | ✓ |
| Tests: `phase7_verify_lto` | ✓ |
| Script: [`scripts/bench-phase7.ps1`](scripts/bench-phase7.ps1) | ✓ |

Success metric **memory safety proofs** — static obligations are listed in `jzero-verify.json`; full Java-level proofs remain an **external_prover** track (Kani / future).

**Phase 8 (Hot reload, observability, enterprise):** done (operational) —

| Item | Status |
|------|--------|
| `link_shared_library_with` + `--library --shared` dylib builds (PIC) | ✓ |
| `jzero watch` debounced reload + `HotReloadSlot` (`jzero-aot-runtime`) | ✓ |
| `jzero-aot-enterprise` SBOM + manifest + JSONL audit log | ✓ |
| CLI `--emit-sbom`, `--emit-manifest`, `--audit-log`, `--trace-json`, `jzero metrics` | ✓ |
| Demo: [`phase8-demo`](examples/phase8-demo/) | ✓ |
| Docs: [`docs/enterprise`](docs/enterprise/) | ✓ |
| Tests: `phase8_enterprise_hot_reload` | ✓ |
| Script: [`scripts/bench-phase8.ps1`](scripts/bench-phase8.ps1) | ✓ |

Success metric **production case studies** — capture SBOM/manifest per release, audit JSONL, and hot-reload generation metrics in your deployment runbooks; use the bench script as a smoke template.

**Roadmap (24-month plan):** all phases **1–8** are operational in-tree; further work is incremental hardening (see “Still Phase *+ / later” notes in [CONTRACT](CONTRACT.md)).
