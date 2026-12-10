# JZero compiler — execution contract (Phase 1)

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

## Core principles

1. **Direct views** — Compiled code may access owned buffers via views (owner, offset, extent, rights). Valid views compile to direct loads/stores when effects preserve invariants.
2. **Memory facts** — Ownership, lifetimes, and aliasing proved at compile time; runtime receives obligations, not rediscovery work.
3. **Recoverable transitions** — Guards before mutation; continuations preserve state when compiled paths defer to dynamic fallbacks (migration era).
4. **AOT plans** — Offline optimization with target-specific variants; metadata binds to final symbol identities after link.

---

## Supported Java subset (Phase 1 target)

### Allowed features

- **Primitive types**: `byte`, `short`, `int`, `long`, `float`, `double`, `boolean`, `char`
- **String**: Immutable, represented as UTF-8 byte slice view
- **Classes**: Single inheritance, no interfaces (Phase 1)
- **Methods**: Static and instance methods, no overloading (Phase 1)
- **Control flow**: `if`, `else`, `while`, `for`, `return`, `break`, `continue`
- **Arrays**: Fixed-size arrays with bounds checking
- **Annotations**: `@JZeroService`, `@ZeroCopy`, `@ArenaScope`

### Forbidden features (Phase 1)

- Reflection
- Dynamic class loading
- Serialization frameworks
- Null (use `Option<T>` pattern)
- Multiple inheritance
- Unadmitted generic programs (see [§ Generics and Parametric Polymorphism](#generics-and-parametric-polymorphism-phase-b1)); legacy “no generics” superseded for validated subsets in Phase B.1+
- Lambdas (use method references)
- Exceptions (use `Result<T, E>` pattern)
- Finalizers
- Synchronized blocks

### Memory model

- All objects allocated in request-scoped arenas
- No garbage collection
- Zero-copy buffer views for I/O
- Stack allocation for escape-analyzed objects

### Threading model

- M:N green threads (fibers)
- No OS thread creation from user code
- Async I/O via io_uring (Linux) / IOCP (Windows) when runtime features are enabled

### Interoperability

- Call existing Java libraries via FFI stubs (**Phase 2**)
- One-way compilation: native binaries are not invoked from a JVM

---

## Bootstrap subset (Phase 1a — done)

Minimal Hello World path: one class, `main`, single `System.out.println("…")`. Still uses the fast IR → `puts` pipeline when `main` is exactly that shape.

## Phase 1b subset (toolchain today)

**Compiles via AST → Cranelift** ([`examples/phase1-demo/Phase1Demo.java`](../examples/phase1-demo/Phase1Demo.java)):

- One `public class` per file; `@JZeroService`, `@ZeroCopy`, `@ArenaScope` on classes/methods (metadata only)
- Primitives, `if` / `while` / `for`, `break` / `continue`, Java-style locals (`int x = …`)
- Fixed `new int[] { … }` arrays with bounds checks and `.length`
- Static methods on the same class (no overloading); `System.out.println` (string literal or `int`)
- Rejects `null` literals at type check

## Phase 2 subset (toolchain today)

**Compiles via AST → Cranelift** ([`examples/phase2-demo/Phase2Demo.java`](../examples/phase2-demo/Phase2Demo.java)):

- `@ArenaScope` on methods — array literals allocate in a fixed bump region (4 KiB stack slab per call)
- `@ZeroCopy` on `int[]` parameters — ABI passes the array header pointer through (8-byte length + elements)
- `MemoryPlan` from `type_check` drives codegen; returning `int[]` is rejected (escape)
- Passing an array to a static call requires `@ZeroCopy` on the corresponding parameter (call-site escape)
- `JZeroBuffers.addressOfElements(int[])` / `bindFromAddress(long address, int byteLength)` — bind external payload bytes into an arena `int[]` (uses `memcpy`; `@ArenaScope` required)

## Phase 3 subset (toolchain today)

**Compiles via AST → Cranelift (optimized)** ([`examples/phase3-demo/Phase3SumBench.java`](../examples/phase3-demo/Phase3SumBench.java)):

- Default codegen: Cranelift `opt_level=speed` + optional SIMD (`CodegenOptions::phase3()`; CLI `--opt`, `--simd`)
- `JZeroSimd.vectorSum(int[])` — 4-wide unrolled reduction over the JZero array layout (+ scalar tail; enables LLVM/Cranelift vectorization under `opt_level=speed`)
- `new int[length]` in `@ArenaScope` methods — zero-filled bump allocation
- Reference benches: `cargo bench -p jzero-aot-codegen --bench phase3_sum_bench`

**Still Phase 3+ / later**: auto-vectorization of arbitrary loops, multi-arch SIMD dispatch tables.

**Still Phase 2+ / later**: mapping Kafka/socket bytes into views without `int[]` literal, full interprocedural escape, inheritance layout, instance methods, strings beyond println, `Result`/`Option` types, green threads.

## Phase 4 subset (toolchain today)

**JSP migrator** ([`examples/jsp-migration-demo/`](../examples/jsp-migration-demo/)):

- `jzero jsp <file>` — scriptlet/expression/directive metrics + `logic_extraction_score`
- `jzero jsp <dir> --scan [--json]` — all `.jsp` / `.jspf` files
- `jzero jsp <file> --emit-dir <out>` — `WelcomeExtracted.java`-style skeletons for manual refactor → `jzero compile`

Markup (JSTL, taglibs) stays out of AOT binaries; imperative Java is the extraction target. See [docs/migration-guide/README.md](docs/migration-guide/README.md).

## Phase 5 subset (toolchain today)

**Runtime + native hosts** ([`examples/kafka-consumer/`](examples/kafka-consumer/), [`examples/http-demo/`](examples/http-demo/)):

- `jzero-aot-runtime` — `I32PayloadView`, `jzero_bind_i32_payload`, and `aot_link` helpers for hosts
- Native host links AOT helpers such as `IngestScoring_runGolden()` for broker-free checks; high-throughput consume paths may mirror scoring in Rust until multi-arg / pointer JZero calls from MSVC are hardened (see `ingest-demo match`)
- I/O backend metadata: `backend_name()`, `IOCP_ENABLED` (Windows), optional Linux `io_uring` feature on `jzero-aot-runtime`
- Minimal HTTP/1.1 helpers: `RequestLine::parse`, `listen_once` (single-connection demo handler)
- CLI `jzero compile --library --object <file.obj>` — type-check without `main`; emit Cranelift object for Rust/C hosts (`IngestScoring`, `HealthService`)
- Kafka ingest host (`ingest-demo`) links AOT scoring in the poll loop; `ingest-demo match` asserts the golden vector

**Still Phase 5+ / later**: full M:N scheduler integration, production HTTP server, Kafka consumer inside `jzero-aot-runtime`, automatic socket → `@ZeroCopy` bind without host glue.

## Phase 6 subset (toolchain today)

**LSP + editor** ([`crates/jzero-lsp`](crates/jzero-lsp/), [`editors/vscode-jzero`](editors/vscode-jzero/)):

- Binary `jzero-aot-lsp` — stdio JSON-RPC via `tower-lsp`
- Live diagnostics from the same parser + `type_check` pipeline as `jzero check`
- Hover + completion tuned for the CONTRACT annotation set and Phase 1b keywords
- Document symbols for the single-class program model
- Optional VS Code / Cursor extension spawns the LSP for `java` workspace files

**Still Phase 6+ / later**: span-backed type errors, go-to-definition across files, refactoring, JSP diagnostics in-editor.

## Phase 7 subset (toolchain today)

**LTO, PGO, verification** ([`examples/phase7-demo/`](examples/phase7-demo/), [`crates/jzero-verify`](crates/jzero-verify/)):

- CLI `jzero compile --lto thin|fat` — forwards `-flto` / `/LTCG` to the host linker
- CLI `--pgo-instrument` / `--pgo-use <profdata>` — LLVM-style profile flags at link (Clang toolchain)
- `jzero verify <file> [--json]` and `jzero compile --emit-verify` → `.jzero-verify.json` (obligations + static discharge)
- [`verification/kani/README.md`](verification/kani/README.md) — external prover workflow for obligations not discharged in-tree

**Still Phase 7+ / later**: Cranelift-native PGO metadata, fat LTO across multiple JZero objects, automated Kani harness generation.

## Phase 8 subset (toolchain today)

**Hot reload, observability, enterprise** ([`examples/phase8-demo/`](examples/phase8-demo/), [`docs/enterprise/`](docs/enterprise/)):

- `jzero compile --library --shared -o svc.dll` — PIC object + host dylib link for `HotReloadSlot`
- `jzero watch <file> --output svc.dll` — debounced rebuild loop with optional `--audit-log`
- `jzero compile --emit-sbom` / `jzero sbom <file>` — `jzero/sbom/1` JSON (CycloneDX-style components)
- `jzero compile --emit-manifest` — `jzero/enterprise/1` deployment manifest tied to SBOM digest
- `jzero compile --trace-json events.jsonl` / `jzero metrics` — compile timings + in-process counter snapshot
- `jzero_runtime::GLOBAL_METRICS` and `HotReloadSlot` for Rust hosts

**Still Phase 8+ / later**: span-level OpenTelemetry export, signed manifests, cluster-wide reload orchestration.

---

## Generics and Parametric Polymorphism (Phase B.1)

Per the **“admit a small exact subset first”** principle: generics are admitted only where the type checker can prove a **concrete memory layout** at every codegen entry point. Phase B.1 defines admission and frontend validation only; **IR monomorphization and Cranelift lowering land in a later phase**.

### Model

1. **Type erasure at source, monomorphization at IR** — Source types follow Java erasure conventions for API shape, but each generic call site that qualifies for the typed path must supply type arguments that map to distinct monomorphic IR instances (Rust-style specialization), not heap-boxed type descriptors. JZero uses Rust-style monomorphization at the IR level (e.g. `List_String`). It explicitly rejects JVM-style runtime type erasure and dynamic dispatch on type parameters.
2. **Bounded type parameters** — `<T extends Comparable<T>>`, `T extends Serializable`, etc. Bounds are checked at declaration and again at each call site; every actual type argument must satisfy the declared bounds using the admitted type relation below.
3. **Wildcards** — `?`, `? extends X`, and `? super X` are parsed and checked for assignability in the **type-checking phase only**. Wildcards do not appear in codegen layouts; they must be resolved or rejected before lowering.

### Admission rule (typed path)

> A generic function or class use qualifies for the typed path **only when** every type parameter is instantiated with an **admitted concrete type** at that call site, and its memory layout can be statically proven.

**Admitted concrete layouts (Phase B.1):** primitives, `String`, fixed primitive arrays (e.g. `int[]`), and fully parameterized class types whose type arguments are themselves admitted concrete types. Type parameters in scope inside a generic declaration are **not** concrete until instantiated.

### Explicit rejections (not admitted)

| Construct | When rejected |
|-----------|----------------|
| **Generic arrays** (`new T[]`, `new T[len]`) | Parse + type-check (no layout for `T[]`) |
| **Reified generics / reflection on type parameters** | Unless explicitly marked `@JZeroReflectable` (**Phase B.2**) |
| **Raw types** (`Box b`, `new Box()`) | Parse + type-check — all generic uses must be fully parameterized |

When a type parameter cannot be resolved to an admitted concrete layout, the compiler reports:

`Generic type parameter 'T' cannot be resolved to an admitted concrete layout. See CONTRACT.md § Generics and Parametric Polymorphism.`

### Direct views and memory facts (Phase C.1)

**Direct access is earned by checks and invariants** — not by trusting annotations alone. Host-owned buffers (`@ZeroCopy int[]` / `byte[]`) lower to IR **Views** (pointer + length + element layout). The compiler emits **memory facts** (`owner_id`, `owner_type`, `max_bounds`, `NoAlias`, `lifetime_scope`) on each view. The optimizer may replace checked `ViewLoad`/`ViewStore` with **unchecked** memory ops only when data-flow proves the index stays within `ViewLength` (e.g. loop `i < buffer.length`). The runtime does not re-check proven facts on every iteration.

#### Host-owned buffers and network I/O (Phase C.2)

**The HostBuffer contract** — A **HostBuffer** is an immutable or mutable **view** of memory owned by the OS or network stack (e.g. io_uring completion buffer, Kafka record payload slice, TCP receive buffer). It is represented in source only as a `@ZeroCopy` `int[]` or `byte[]` parameter; the compiler records `owner_type` `HostNetwork` or `KafkaPayload` in view metadata.

1. **No cloning** — The type checker rejects assigning a `@ZeroCopy` host parameter to a normal `byte[]` / `int[]` local, calling serializers, or any path that would copy host bytes into an arena or heap-shaped array. Host data is consumed only through View IR loads/stores.
2. **Lifetime scope** — The view is valid only for the **network callback** (or equivalent host invoke scope). When the callback returns, the view is invalid. Returning a host buffer, storing it in a `static` field, or otherwise escaping it is a **lifetime escape** and is rejected at compile time.
3. **Earned unchecked access** — For fixed-width reads (e.g. `offset` plus four bytes for a big-endian `int`), the compiler proves `offset + extent ≤ length` once at entry; the optimizer may elide per-byte bounds traps inside the hot path.

No io_uring or socket syscalls are required in Phase C.2; hosts simulate the buffer header (pointer + length) in tests and native harnesses.

### Toolchain status (Phase B.1 today)

- **CONTRACT.md** (this section), **AST**, **parser**, and **type checker** accept and validate bounded generics, parameterized types, and wildcards in type positions.
- **Codegen / IR / runtime** — unchanged; programs that use generic types in executable paths are validated now and will lower in Phase B.2+.

---

## Null, exceptions, and errors

- References map to `Option`-like IR; no Java `null` in generated code.
- No checked exceptions; recoverable failures use `Result<T, E>` lowering (as phases land).
- CLI parse/type errors use `ariadne` diagnostics (`jzero check` / `jzero compile`).

## Object layout (planned)

Structural shadow classes: fixed field order, minimal header, stack allocation when escape analysis proves local lifetime.

## Debugging

- CLI: `RUST_LOG=debug` with `tracing-subscriber`
- Dev-profile binaries link against the platform C library for Phase 1 `println` smoke tests
- Full debug symbols and stack traces: later roadmap phase (see [ROADMAP.md](ROADMAP.md))