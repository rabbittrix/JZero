> **v0.2.0 — Early production.** Ready for pilots and CONTRACT-subset workloads. **Not yet a universal JVM replacement.**  
> Install: [GitHub Releases](https://github.com/rabbittrix/jzero/releases) · `cargo install jzero-aot-cli` · [docs/INSTALL.md](docs/INSTALL.md)

# JZero compiler

**Zero GC. Zero copy. Zero JVM.**

JZero is an ahead-of-time (AOT) compiler written in Rust. It turns a **strict subset of Java** into **standalone native executables**—no JVM, no garbage collector, and a memory model built around arenas and zero-copy buffer views ([execution contract](CONTRACT.md)).

Use it when you want to:

- **Retire legacy stacks** (JSP scriptlets, servlet-era WARs) by extracting logic and compiling hot paths to native code.
- **Ship modern services** (Spring-style HTTP/Kafka handlers) as small binaries once business logic is expressed in the JZero subset.
- **Keep one language** for teams that already know Java, without shipping a runtime on every host.

Path to JVM parity and v1.0: [docs/PATH_TO_V1.md](docs/PATH_TO_V1.md).

---

## Supported vs. not supported

| Supported (v0.2.0) | Not supported (yet) |
|--------------------|---------------------|
| CONTRACT Java subset: primitives, control flow, methods, `int[]`, annotations (`@JZeroService`, `@ZeroCopy`, `@ArenaScope`) | Full Java syntax and standard library |
| Arena allocation and zero-copy `int[]` views | Dynamic reflection, GC heap semantics |
| JSP scriptlet / EL extraction and metrics (`jzero jsp`) | JSP runtime, taglibs, servlet containers |
| Native compile + link, library objects, shared libs (`--shared`), hot reload (`watch`) | Spring Boot / classpath drop-in |
| LSP diagnostics, hover, completion | Complete Java IDE parity |
| Verify / SBOM / enterprise sidecars (optional) | Universal memory-safety proofs without external provers |

Details: [CONTRACT.md](CONTRACT.md), [docs/INSTALL.md](docs/INSTALL.md).

---

## Install

### Prebuilt binaries (no Rust required)

Download the latest release for your OS from **[GitHub Releases](https://github.com/rabbittrix/jzero/releases)** (tag `v0.2.0+):

- [Windows x64](https://github.com/rabbittrix/jzero/releases) — `jzero-x86_64-pc-windows-msvc.zip` (`jzero-aot.exe`, `jzero-aot-lsp.exe`)
- [Linux x64](https://github.com/rabbittrix/jzero/releases) — `jzero-x86_64-unknown-linux-gnu.tar.gz`
- [macOS ARM64](https://github.com/rabbittrix/jzero/releases) — `jzero-aarch64-apple-darwin.tar.gz`

Verify `.sha256` checksums next to each archive. Full steps: [docs/INSTALL.md](docs/INSTALL.md).

### Rust developers (crates.io)

Crates use the **`jzero-aot-*`** prefix (plain `jzero-*` on crates.io is a different project).

```bash
rustup update stable   # MSRV 1.88+; `rust-toolchain.toml` pins the dev/CI toolchain
cargo install jzero-aot-cli
jzero-aot --version
```

### Build from source

```bash
git clone https://github.com/rabbittrix/jzero.git
cd jzero
cargo build --release
```

Run the CLI without installing:

```bash
# Linux / macOS
cargo run -p jzero-aot-cli -- --help

# Windows (PowerShell)
cargo run -p jzero-aot-cli -- --help
```

Binary name in release builds: **`jzero-aot`** (package `jzero-aot-cli`).

---

## Quick start — Hello World (works today)

**1. Sample program** ([`examples/hello-world/HelloWorld.java`](examples/hello-world/HelloWorld.java)):

```java
public class HelloWorld {
    public static void main(String[] args) {
        System.out.println("Hello, JZero compiler!");
    }
}
```

**2. Type-check only**

```bash
cargo run -p jzero-aot-cli -- check examples/hello-world/HelloWorld.java
```

**3. Compile to a native executable**

```bash
cargo run -p jzero-aot-cli -- compile examples/hello-world/HelloWorld.java -o hello
./hello          # Linux / macOS
.\hello.exe      # Windows
```

**4. Object file only** (skip link; inspect codegen output)

```bash
cargo run -p jzero-aot-cli -- compile examples/hello-world/HelloWorld.java --object hello.obj   # Windows
cargo run -p jzero-aot-cli -- compile examples/hello-world/HelloWorld.java --object hello.o     # Linux
```

Pipeline: **lexer → parser → type-check → IR → optimizer → Cranelift → link** (`puts` for the string literal today).

---

## CLI commands

| Command | Purpose |
|--------|---------|
| `jzero-aot compile <file.java> -o <binary>` | Full AOT compile + link |
| `jzero-aot compile <file.java> --object <file.o>` | Emit object only |
| `jzero-aot check <file.java>` | Parse + type-check, no codegen |
| `jzero-aot jsp <path>` | JSP migration report (single file) |
| `jzero-aot jsp <dir> --scan` | Scan tree for `.jsp` |
| `jzero-aot jsp <path> --json` | JSON report for CI |
| `jzero-aot verify <file> [--json]` | Proof-obligation report |
| `jzero-aot sbom <file>` | SBOM JSON (no link) |
| `jzero-aot watch <file> -o svc.dll --library` | Debounced dylib rebuild |

Installed via `cargo install` or a release zip: run **`jzero-aot`** on your `PATH`.

---

## Migration path A — Legacy JSP / servlet apps

Typical flow: **inventory JSP → extract scriptlets → rewrite as JZero Java → compile → serve HTML separately**.

**1. Scan a legacy webapp directory**

```bash
cargo run -p jzero-aot-cli -- jsp path/to/legacy-webapp --scan --json
```

Example on the repo demo:

```bash
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo/welcome.jsp --json
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo --scan
```

**2. What you get today**

JSON like `scripts_extracted` / `el_expressions` counts (stub extractor in `jzero-jsp-migrator`; full `lol_html` rewriting is on the [roadmap](ROADMAP.md)).

**3. Target end state** (from [docs/migration-guide/README.md](docs/migration-guide/README.md))

```text
welcome.jsp          →  WelcomeService.java (extracted logic)
                      →  jzero-aot compile WelcomeService.java -o welcome-svc
                      →  static/nginx serves templates; binary handles API/business rules
```

**4. Example JSP** (demo only—not compiled as JSP):

See [`examples/jsp-migration-demo/welcome.jsp`](examples/jsp-migration-demo/welcome.jsp) for a **tightly coupled** legacy page (includes, taglib, scriptlets + EL, session beans). The migrator extracts scriptlets into plain Java for `jzero-aot compile`; markup stays out of the binary.

Manual step today: move the scriptlet body into a `public class` method in the JZero subset, then `compile`.

---

## Migration path B — Modern Spring Boot services

Spring Boot is **not** compiled as-is: there is no classpath scanning, no Spring context, and no bytecode reflection in Phase 1. The intended model is **extract or rewrite** the handler/body into plain Java that matches [CONTRACT.md](CONTRACT.md), then AOT-compile.

**1. Identify a thin entry** (controller or listener) you want native:

```java
// Today: Spring Boot (runs on JVM)
@RestController
public class OrderController {
    @GetMapping("/orders/{id}")
    public Order getOrder(@PathVariable long id) {
        return orderService.findById(id);
    }
}
```

**2. Target shape** (JZero Phase 1 direction — annotations signal AOT services):

```java
@JZeroService
public class OrderController {
    public static Order getOrder(long id) {
        return OrderService.findById(id);
    }

    public static void main(String[] args) {
        // Bootstrap v0.1: replace with HTTP server as runtime lands (Phase 5)
        System.out.println("Order service ready");
    }
}
```

**3. Commands** (once logic is in the bootstrap or expanded subset):

```bash
jzero-aot check src/main/java/com/example/OrderController.java
jzero-aot compile src/main/java/com/example/OrderController.java -o order-svc
```

**4. Kafka / high-throughput consumers**

Planned pattern: `@ZeroCopy` listeners over direct buffers — see the [KRaft Kafka ingest demo](examples/kafka-consumer/README.md) (`IngestHotPath.java` compiles with `jzero-aot` today; Rust host + transactions track Phase 5 linking).

**5. Practical order for a Spring monolith**

| Step | Action |
|------|--------|
| 1 | List REST controllers, `@KafkaListener`, and scheduled jobs |
| 2 | Move pure Java logic into static methods or small classes without Spring imports |
| 3 | Replace `null` with explicit types / `Option` patterns per contract |
| 4 | `jzero-aot check` each unit; fix until the subset accepts it |
| 5 | `jzero-aot compile` deployable binaries; keep Spring only where JVM is still required |

---

## What compiles today

The **Phase 1b–8 CONTRACT subset** is documented in [CONTRACT.md](CONTRACT.md). Start from [`examples/phase1-demo`](examples/phase1-demo/) through [`examples/phase8-demo`](examples/phase8-demo/). Anything outside CONTRACT may parse but will fail type-check or codegen.

**Windows linking:** building JZero from source prefers `rust-lld` via [`.cargo/config.toml`](.cargo/config.toml). Running `jzero-aot compile` for your `.java` may still need `rust-lld`, `clang`, or MSVC `link` on `PATH`—see [docs/INSTALL.md](docs/INSTALL.md).

---

## Repository layout

| Path | Description |
|------|-------------|
| [`crates/`](crates/) | Compiler crates (`jzero-aot-*` on crates.io) |
| [`examples/hello-world/`](examples/hello-world/) | Minimal AOT sample |
| [`examples/phase2-demo/`](examples/phase2-demo/) | `@ArenaScope` bump + `@ZeroCopy int[]` views |
| [`examples/phase3-demo/`](examples/phase3-demo/) | Cranelift speed opts + `JZeroSimd.vectorSum` |
| [`examples/jsp-migration-demo/`](examples/jsp-migration-demo/) | Legacy JSP coupling + `jzero jsp --scan` metrics |
| [`examples/kafka-consumer/`](examples/kafka-consumer/) | KRaft Kafka ingest demo (transactions, fixed layout, AOT scoring) |
| [`docs/`](docs/) | Setup, migration, publishing |
| [`scripts/`](scripts/) | Workspace init, crates.io publish helpers |

**Compiler crates** (local folder → crates.io name):

| Folder | crates.io | Role |
|--------|-----------|------|
| `jzero-lexer` | `jzero-aot-lexer` | Tokenizer |
| `jzero-parser` | `jzero-aot-parser` | Recursive-descent parser |
| `jzero-ast` | `jzero-aot-ast` | AST + spans |
| `jzero-types` | `jzero-aot-types` | Type checking |
| `jzero-ir` | `jzero-aot-ir` | SSA IR |
| `jzero-optimizer` | `jzero-aot-optimizer` | Optimizer passes |
| `jzero-codegen` | `jzero-aot-codegen` | Cranelift backend |
| `jzero-verify` | `jzero-aot-verify` | Proof-obligation reports (`jzero verify`) |
| `jzero-enterprise` | `jzero-aot-enterprise` | SBOM, manifest, audit log (Phase 8) |
| `jzero-runtime` | `jzero-aot-runtime` | Runtime (growing) |
| `jzero-arena` | `jzero-aot-arena` | Arena allocator |
| `jzero-scheduler` | `jzero-aot-scheduler` | M:N scheduler (stub) |
| `jzero-lsp` | `jzero-aot-lsp` | LSP (diagnostics, hover, completion) |
| `jzero-jsp-migrator` | `jzero-aot-jsp-migrator` | JSP extraction |
| `jzero-cli` | `jzero-aot-cli` | CLI (`jzero-aot` binary) |
| `jzero-benchmarks` | *(workspace only)* | JVM vs JZero Kafka extract benchmarks (Phase D.3) |

---

## Development

```bash
# Full test suite
cargo test --workspace

# Formatter / linter (if installed)
cargo fmt --all
cargo clippy --workspace -- -D warnings
```

See [CONTRIBUTING.md](CONTRIBUTING.md), [ARCHITECTURE.md](ARCHITECTURE.md), [docs/WORKSPACE_SETUP.md](docs/WORKSPACE_SETUP.md).

**CI / releases:** `.github/workflows/ci.yml` (test, clippy, fmt) and `release.yml` (binaries on version tags).

**Publish to crates.io (maintainers):** `.\scripts\publish.ps1` (dry-run by default) — [docs/PUBLISHING.md](docs/PUBLISHING.md).

---

## Performance evidence (Phase C–D)

JZero is no longer only a compiler design on paper — zero-copy and bounds elimination are measured against a JVM baseline:

- [docs/PROOF_OF_ZERO_COPY.md](docs/PROOF_OF_ZERO_COPY.md) — Cranelift CLIF showing `notrap` loads on the Kafka hot path
- [docs/BENCHMARK_RESULTS.md](docs/BENCHMARK_RESULTS.md) — Phase D.3.1 suite: Kafka extract, 1 MiB CRC32, 50-field order parse, branch-heavy scan, 10k HashMap lookups (hdrhistogram P99 + peak RSS); regenerate with `cargo run -p jzero-benchmarks --release --bin benchmark_report`

---

## Roadmap & docs

- [ROADMAP.md](ROADMAP.md) — phased delivery (JSP migrator, runtime, LSP, …)
- [CONTRACT.md](CONTRACT.md) — language subset, memory, threading
- [Instructions.md](Instructions.md) — full product context
- [CHANGELOG.md](CHANGELOG.md) — release notes

---

## Author

**Roberto de Souza** — [rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com)  
GitHub: [rabbittrix/jzero](https://github.com/rabbittrix/jzero)

---

## License

Dual-licensed under [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT).

Copyright (c) 2025 Roberto de Souza.