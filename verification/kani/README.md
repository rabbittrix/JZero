# Kani / external prover hook (Phase 7)

JZero discharges these obligations **statically** today (see `jzero verify` / `jzero-aot-verify`):

- No null literals
- Single-class programs
- Array bounds checks in codegen
- No array returns (escape)
- `@ZeroCopy` call discipline
- `@ArenaScope` bump limits

The obligation `full-memory-safety` is marked **`external_prover`** for tools such as [Kani](https://model-checking.github.io/kani/) on extracted Rust shims or hand-written models.

Suggested workflow:

1. `jzero verify MyService.java --json -o my-service.verify.json`
2. Map discharged ids to assumptions in a Kani harness over your Rust host boundary.
3. Keep sync with `runtime_abi` in the verify report and `jzero-aot-runtime::RUNTIME_ABI`.