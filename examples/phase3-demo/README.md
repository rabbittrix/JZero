# Phase 3 demo — SIMD `vectorSum` and Cranelift tuning

Compiles with Phase 3 defaults (`opt_level=speed`, SIMD on x86_64/aarch64):

```powershell
jzero compile examples/phase3-demo/Phase3SumBench.java -o phase3-sum.exe
.\phase3-sum.exe
```

Expect stdout: `Phase 3 simd ok`.

Compare throughput with the reference harness:

```powershell
.\scripts\bench-phase3.ps1
```