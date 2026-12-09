# Contributing to the JZero compiler

**Author / maintainer:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

## Requirements

- Rust 1.75+ (see `rust-version` in the workspace `Cargo.toml`)
- `cargo test` and `cargo fmt` before submitting changes

## Workflow

1. Fork or branch from `main`
2. Make atomic commits; each should leave the workspace building
3. Add tests for lexer/parser/IR changes under `tests/` or crate `#[cfg(test)]`
4. Update `CHANGELOG.md` for user-visible changes

## Code standards

- Rust only; Cranelift is the sole native codegen dependency
- Minimize `unsafe`; document invariants when unavoidable
- Public APIs need doc comments with examples where practical
- Property tests with `proptest` for parsers and IR transforms

## Commit policy

Per project policy, integration may be maintainer-gated. External contributors should still open PRs with full CI green locally.