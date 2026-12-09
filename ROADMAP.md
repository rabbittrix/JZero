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

**Phase 1b (language subset):** done for the operational slice mapped from the PDF admission rules — primitives, control flow, bounded arrays, static methods, annotations; see [`examples/phase1-demo`](examples/phase1-demo/) and [docs/EXECUTION_CONTRACT_PDF_MAP.md](docs/EXECUTION_CONTRACT_PDF_MAP.md). View leases / arenas in codegen remain Phase 2.

Current milestone: **Phase 2 — Arena & buffer views** (next).
