# JZero compiler roadmap

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

24-month plan (summary). See `Instructions.md` for full context.

| Phase | Months | Focus | Success signal |
|-------|--------|-------|----------------|
| 1 | 1–3 | Workspace, lexer/parser, AST, IR, Hello World AOT | Native binary, compile &lt; 1s |
| 2 | 4–6 | Arena, ownership, escape analysis, buffer views | 10× alloc vs JVM heap (target) |
| 3 | 7–9 | Cranelift tuning, SIMD, benchmarks | Within 10% of hand-written Rust (target) |
| 4 | 10–12 | JSP migrator | 90% logic extraction (target) |
| 5 | 13–15 | Runtime, io_uring/IOCP, Kafka/HTTP | 1M conn / 1GB (target) |
| 6 | 16–18 | LSP, IDE plugins | Parity with Java DX (target) |
| 7 | 19–21 | PGO, LTO, formal verification hooks | Memory safety proofs (target) |
| 8 | 22–24 | Hot reload, observability, enterprise | Production case studies |

Current milestone: **Phase 1 — Foundation**.
