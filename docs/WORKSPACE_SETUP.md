# JZero compiler — workspace setup

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

Section 1 of the initialization guide is applied in this repository.

## Directory layout

| Path | Purpose |
|------|---------|
| `crates/jzero-lexer` … `jzero-cli` | 13 workspace crates |
| `tests/unit`, `tests/integration`, `tests/benchmarks/benches` | Integration & bench harness |
| `examples/*` | Hello World, Kafka stub, JSP demo |
| `docs/*` | Specification, migration, performance |

## Windows (PowerShell)

From repo root:

```powershell
.\scripts\init-directories.ps1
cargo build --workspace
cargo test --workspace
```

## Linux / macOS

```bash
# From repo root — same tree as init-directories.ps1
mkdir -p crates/jzero-{lexer,parser,ast,types,ir,optimizer,codegen,runtime,arena,scheduler,lsp,jsp-migrator,cli}/src
mkdir -p tests/{unit,integration,benchmarks/benches}
mkdir -p examples/{hello-world,kafka-consumer,jsp-migration-demo}
mkdir -p docs/{specification,migration-guide,performance-tuning}
```

## Verify

```bash
cargo run -p jzero-aot-cli -- check examples/hello-world/HelloWorld.java
cargo run -p jzero-aot-cli -- compile examples/hello-world/HelloWorld.java -o hello
```

Root workspace manifest: [`Cargo.toml`](../Cargo.toml).
