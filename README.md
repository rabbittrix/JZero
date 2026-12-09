# JZero compiler

**Zero GC. Zero copy. Zero JVM.**

JZero is an ahead-of-time (AOT) compiler written in Rust. It turns a **strict subset of Java** into **standalone native executables**—no JVM, no garbage collector, and a memory model built around arenas and zero-copy buffer views ([execution contract](CONTRACT.md)).

Use it when you want to:

- **Retire legacy stacks** (JSP scriptlets, servlet-era WARs) by extracting logic and compiling hot paths to native code.
- **Ship modern services** (Spring-style HTTP/Kafka handlers) as small binaries once business logic is expressed in the JZero subset.
- **Keep one language** for teams that already know Java, without shipping a runtime on every host.

> **Honest status (v0.1):** Phase 1b–4 subsets in [CONTRACT.md](CONTRACT.md) compile or migrate as documented. Java phase demos include local annotation stubs under `examples/` so IDE Java support stays green. Spring Boot “point at `pom.xml`” is still future work.

---

## Install

### From crates.io (recommended when published)

Crates are published under the **`jzero-aot-*`** prefix (the plain `jzero-*` names on crates.io belong to another project).

```bash
# Rust 1.85+ required (edition 2024)
rustup update stable

cargo install jzero-aot-cli
jzero-aot --version
```

On Windows you need a host linker for the final link step (`clang`, MSVC `link`, or `rust-lld` from the Rust toolchain). See [docs/WORKSPACE_SETUP.md](docs/WORKSPACE_SETUP.md).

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

Installed via `cargo install`: use `jzero-aot` instead of `cargo run -p jzero-aot-cli --`.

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

## What compiles in v0.1 (bootstrap)

| Supported now | Coming in Phase 1 pipeline |
|---------------|----------------------------|
| One `public class` per file | Primitives, `if` / `while` / `for` |
| `public static void main(String[] args)` | `let`, arrays, methods |
| `System.out.println("literal")` | `@JZeroService`, arenas in codegen |
| UTF-8 `.java` on disk | Full `main` bodies beyond println |

Anything else may **parse** in the frontend but will fail **type-check** or **codegen** until those phases land.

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

**Publish to crates.io:** [docs/PUBLISHING.md](docs/PUBLISHING.md).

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