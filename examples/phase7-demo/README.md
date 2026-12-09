# Phase 7 — LTO, PGO, verification

## Thin LTO at link

```powershell
cargo run -p jzero-aot-cli --release -- compile examples/phase1-demo/Phase1Demo.java `
  -o phase1-lto.exe --lto thin --emit-verify
```

Requires a host linker that understands `-flto=thin` (Clang) or `/LTCG` (MSVC `link.exe`).

## PGO (LLVM instrumentation via Clang link)

```powershell
# 1. Instrumented binary
cargo run -p jzero-aot-cli --release -- compile examples/hello-world/HelloWorld.java `
  -o hello-instr.exe --pgo-instrument

# 2. Run to collect *.profraw, merge with llvm-profdata, then:
cargo run -p jzero-aot-cli --release -- compile examples/hello-world/HelloWorld.java `
  -o hello-pgo.exe --pgo-use merged.profdata
```

Cranelift object code benefits mainly from link-time flags on the runtime glue; full PGO across Java lowering is a later milestone.

## Verification sidecar

`jzero verify examples/phase1-demo/Phase1Demo.java --json`

Or `jzero compile … --emit-verify` writes `<exe>.jzero-verify.json` with proof obligations + discharged checks.