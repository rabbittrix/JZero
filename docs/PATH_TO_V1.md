# Path to JZero v1.0 (post–0.2.0)

**v0.2.0** is **early production** for the [CONTRACT](../CONTRACT.md) subset only. This document tracks work toward **v1.0** without changing the core rule: the **execution contract** (CONTRACT.md) comes first; **Cranelift** is the encoding—we do not invent a new wire format unless evidence shows concrete wins.

## Current state (v0.2.0)

| Shipped | Not yet (JVM drop-in gap) |
|---------|---------------------------|
| Lexer → parser → AST → type-check → IR → Cranelift → link | Full Java, `java.*` stdlib, complex generics |
| JSP extraction, LSP (stdio + VS Code path) | Spring Boot / classpath replacement |
| Shared libs, watch, verify, enterprise sidecars | M:N scheduler + production io_uring / IOCP stack |
| `jzero-aot-*` on crates.io, GitHub Release binaries (tag `v*`) | Fuzzing, published benchmarks, differential vs HotSpot |

## Phase A — v0.2.0 release engineering ✅

Version **0.2.0**, CHANGELOG, CI (`.github/workflows/ci.yml`), releases (`release.yml`), [INSTALL.md](INSTALL.md), README install matrix, `scripts/publish.sh` / `publish.ps1`. Maintainer: tag **`v0.2.0`** on `main` after CI is green to publish GitHub Release assets.

## Phase B — Full Java parity (roadmap)

- **B.1 Generics:** ✅ CONTRACT admission + AST/parser/type-check (monomorphization in IR deferred).
- **B.2 Reflection:** `@JZeroReflectable` + compile-time metadata; no unchecked dynamic reflection on the typed path.
- **B.3 Stdlib (staged):** `java.lang` core → collections on arenas → I/O as zero-copy views → concurrency via scheduler.
- **B.4 Annotations:** parse-time processor for metadata tables.

## Phase C — Advanced runtime

- **C.1** M:N scheduler (`jzero-scheduler`): work-stealing, arena stacks, recoverable continuations.
- **C.2** Async I/O: io_uring (Linux), IOCP (Windows), kqueue / shim (macOS).
- **C.3** Native Kafka client over zero-copy buffers.
- **C.4** HTTP/1.1–2 + TLS 1.3 (e.g. rustls).

## Phase D — Production hardening

- Fuzzing (lexer, parser, JSP, codegen), proptest for memory facts, `VERIFICATION.md`, `BENCHMARKS.md`, differential testing vs HotSpot for CONTRACT programs.

## Phase E — Architectural discipline

Every feature: **(1)** CONTRACT admission rule, **(2)** checked adapter, **(3)** documented fallback. See future **ARCHITECTURE.md** section “Execution contract vs binary encoding.”

## v1.0 declaration criteria

All of Phases A–E done; a real legacy JSP app migrated end-to-end with measurable gain (target: ≥50% memory, ≥3× throughput, ≥10× startup vs JVM); README, CHANGELOG, BENCHMARKS.md, VERIFICATION.md, INSTALL.md, CONTRACT.md aligned.

**Do not re-implement Phases 1–8 compiler frontend/backend**—extend via CONTRACT and incremental PRs (B.1, B.2, …).