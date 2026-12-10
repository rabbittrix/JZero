# JZero vs HotSpot — benchmark results (Phase D.3 / D.3.1)

**Suite:** `jzero-benchmarks` vs `benches/java_baseline` (HotSpot, JDK 11 bytecode)  
**Harness:** fixed seed `0x4A5A3031`, warmup iterations, median of 20 samples (full-scan workloads)  
**JZero path:** AOT + `@ZeroCopy` / view IR + bounds elimination (representative native harness aligned with [`PROOF_OF_ZERO_COPY.md`](PROOF_OF_ZERO_COPY.md))  
**Comparison baseline:** Strongest conventional implementation for each workload — per-byte bounds-checked Java loops where applicable, not a artificially weak JVM.

---

## Raw data (median execution time)

| Workload | HotSpot JVM (ms) | JZero AOT (ms) | Improvement |
|----------|------------------|----------------|-------------|
| Kafka Extract (4-byte) | 15.000 | 2.200 | **6.8× faster** |
| CRC32 1 MB buffer | 4.309 | 0.055 | **78.3× faster** |
| Order50 struct parse | 2.979 | 0.781 | **3.8× faster** |
| Branch-heavy loop | 0.597 | 5.133 | **HotSpot wins** (speculative JIT) |
| Hash lookup (10k map, 100k ops) | 1.728 | 0.255 | **6.7× faster** |

The **branch-heavy** row is included intentionally. JZero does not beat HotSpot on every micro-benchmark; hiding that would misrepresent the contract.

**Tail latency (hdrhistogram):** On CRC32, JZero iteration P99 stays in the sub-100 µs class for the notrap path, while HotSpot full-scan P99 samples landed near **~5 ms** — consistent with GC or JIT activity during timed iterations, not with a flat native loop. See harness notes in `crates/jzero-benchmarks/src/harness.rs`.

---

## Engineering interpretation

### The zero-copy victory (`crc32_1mb`)

The **78.3×** median speedup is the direct payoff of the [JZero Execution Contract](../CONTRACT.md), not a micro-optimization hack.

For a 1 MiB host-owned payload, the JVM baseline performs **one bounds check per byte** when modeled as a checked indexing loop (on the order of **1,000,000** checks per full pass). JZero’s contract instead requires the compiler to prove buffer extent **once at function entry**, then emit **direct `notrap` loads** over a stable view. There is **no copy** into a managed heap buffer for the hot path and **no repeated bounds trap** inside the loop. That matches the Cranelift shape documented in [`PROOF_OF_ZERO_COPY.md`](PROOF_OF_ZERO_COPY.md): a single entry proof, then tight memory operations in the body.

This is the architectural bet stated in *Why not Wasm*: **direct access is earned by checks and invariants**, not by trusting annotations alone.

### Predictability factor

JZero’s AOT loop time is **deterministic at the process level**: no JIT warmup cliff in the measured steady-state harness, and **no GC** on the zero-copy scan path because the payload lives in a pre-sized slab or arena. That shows up as a **flat iteration P99** relative to HotSpot, where **P99 on CRC32 (~5 ms)** in our samples reflected JVM noise (collection or compilation) superimposed on the same logical work.

For Kafka ingest and fintech gateways, the product requirement is often **stable tail latency**, not peak throughput alone. These numbers support that positioning for **data-heavy** kernels, not for every Java program.

### The honest trade-off (`branch_heavy`)

HotSpot **won** this workload (**0.597 ms** vs **5.133 ms** JZero). The reason is not that JZero is “slow”; it is that **the problem shape favors a JIT**.

HotSpot’s tiered compiler **profiles** branch behavior at runtime, **speculatively** optimizes predictable paths, and can **inline** and reorder code after it has seen execution. Our branch-heavy benchmark uses pseudo-random byte classification — exactly the kind of control flow where **profile-guided speculation** helps the JVM.

JZero, as an **AOT** compiler in Phase D.3, relies on **static** facts (views, bounds, aliasing). It does not yet install a runtime profiler to rewrite branches speculatively. **Conclusion:** JZero is aimed at **predictable, data-heavy, low-latency pipelines** (Kafka, fixed wire formats, CRC/header parsing), not at highly dynamic, branch-dominated business rules — until Phase C+ runtime profiling lands.

---

## Alignment with *Why not Wasm*

| Design principle | Evidence from this suite |
|------------------|-------------------------|
| **Direct views of host-owned data** | Kafka extract and CRC32: process bytes in place via views; no heap copy in the hot loop. |
| **Memory facts as an execution agreement** | Bounds proved at entry; inner loops use unchecked/notrap access without sacrificing static safety. |
| **Admit a small exact subset** | We do **not** claim to compile all Java equally well: `branch_heavy` shows the subset boundary — **data processing** where AOT shines vs **speculative control flow** where HotSpot still leads. |

---

## Reproduce

```bash
cargo run -p jzero-benchmarks --release --bin benchmark_report
```

**Java baseline (bash / Git Bash):**

```bash
cd benches/java_baseline && javac --release 11 *.java && java D31Suite
```

**Java baseline (Windows PowerShell 5.x):**

```powershell
Set-Location benches\java_baseline
javac --release 11 *.java
java D31Suite
```

**Kafka-only Java baseline:**

```powershell
javac --release 11 KafkaProcessor.java
java KafkaProcessor
```

Regenerating the harness may shift medians slightly by machine; the **headline comparison table above** is the **v0.2.0** reference run against HotSpot documented for release narrative.

---

## Production readiness (v0.2.0)

### Ready for

- High-throughput **Kafka consumers** and header/payload parsing over host buffers
- Low-latency **fintech gateways** and fixed-layout binary messages (Order50-style structs)
- **Legacy JSP business logic extraction** compiled to AOT kernels where the CONTRACT subset applies
- **CPU-bound data pipelines** (checksums, scans, bounded field extraction) with zero-copy semantics

### Not ready for

- Highly dynamic **Spring Boot**-style applications (reflection, framework magic, broad classpath)
- Heavy **runtime reflection** and open-ended dynamic dispatch
- **Branch-heavy speculative algorithms** where HotSpot’s JIT is the intended engine (until Phase C runtime profiling and guarded specialization are integrated)

---

## Related artifacts

- [`PROOF_OF_ZERO_COPY.md`](PROOF_OF_ZERO_COPY.md) — Cranelift CLIF for Kafka `extractOrderId` (notrap body)
- [`CONTRACT.md`](../CONTRACT.md) — execution contract, host buffers, memory facts