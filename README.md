# JZero compiler

**Zero GC. Zero Copy. Zero Overhead. Zero JVM.**

The JZero compiler is an Ahead-of-Time (AOT) compiler written in Rust that compiles a growing subset of Java (and JSP-extracted logic) into standalone native binaries with deterministic memory behavior and no garbage collector.

## Status

Phase 1 (Foundation) is in progress:

- Cargo workspace with all crates stubbed
- Java subset lexer/parser (Hello World path)
- SSA IR skeleton and Cranelift code generation hook
- CLI: `jzero compile <file.java> -o <binary>`

See [ROADMAP.md](ROADMAP.md) and [CONTRACT.md](CONTRACT.md) for scope and the execution contract.

## Quick start

```bash
cargo build --release
cargo run -p jzero-cli -- compile examples/hello-world/HelloWorld.java -o hello
```

On Linux x86_64 the emitted binary prints the string literal from the compiled `println` call when the program matches the Phase 1 subset.

## Workspace layout

| Crate | Role |
|-------|------|
| `jzero-lexer` | Java tokenizer |
| `jzero-parser` | Chumsky parser |
| `jzero-ast` | AST with source spans |
| `jzero-types` | Type checking |
| `jzero-ir` | SSA intermediate representation |
| `jzero-optimizer` | Optimization passes |
| `jzero-codegen` | Cranelift backend |
| `jzero-runtime` | Minimal runtime |
| `jzero-arena` | Bump arena allocator |
| `jzero-scheduler` | M:N scheduler (stub) |
| `jzero-lsp` | LSP server (stub) |
| `jzero-jsp-migrator` | JSP extraction (stub) |
| `jzero-cli` | Command-line driver |

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) — pipeline overview
- [CONTRIBUTING.md](CONTRIBUTING.md) — development workflow
- [CONTRACT.md](CONTRACT.md) — execution contract and Phase 1 Java subset
- [CHANGELOG.md](CHANGELOG.md) — release notes
- [AUTHORS.md](AUTHORS.md) — project author

## Author

Roberto de Souza — [rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Copyright (c) 2025 Roberto de Souza.