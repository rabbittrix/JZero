# JZero compiler — performance tuning

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

Phase 7 CLI link tuning:

- `jzero compile --lto thin|fat` — link-time optimization (host linker)
- `jzero compile --pgo-instrument` / `--pgo-use profdata` — LLVM PGO at link
- Cranelift `opt_level` remains `--opt none|speed` (Phase 3)

Arena sizing and scheduler workers remain future work.