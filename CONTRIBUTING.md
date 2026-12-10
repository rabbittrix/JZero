# Contributing to the JZero compiler

**Author / maintainer:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

## Requirements

- **Pinned toolchain:** `rust-toolchain.toml` (currently **1.97.1**). `rustup` uses it automatically in this repo; it should match Cursor/rust-analyzer’s proc-macro rustc so derives like `thiserror` work in the IDE.
- **MSRV:** `rust-version` in the workspace `Cargo.toml` (currently **1.88**). CI job `msrv` checks `cargo check --workspace` on that version.
- `cargo test --workspace`, `cargo fmt --all`, and `cargo clippy --workspace -- -D warnings` before submitting changes
- CI runs the same checks on Ubuntu, Windows, and macOS (see `.github/workflows/ci.yml`)

After changing the pinned toolchain version, rebuild and **restart rust-analyzer** in the editor.

```bash
# bash / Git Bash
cargo clean && cargo check --workspace --locked
```

```powershell
# Windows PowerShell 5.x (`&&` is not supported)
cargo clean; cargo check --workspace --locked
# or: .\scripts\refresh-toolchain.ps1
```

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

## Releases

1. Merge to `main` with CI green.
2. Tag `vX.Y.Z` (e.g. `v0.2.0`) — the **GitHub Release** workflow builds and uploads `jzero-aot` / `jzero-aot-lsp` for Linux, Windows, and macOS.
3. **crates.io** is a separate **maintainer-only** step after the release pipeline succeeds:

   ```powershell
   # dry-run (default)
   .\scripts\publish.ps1

   # upload (respects crates.io rate limits)
   .\scripts\publish.ps1 -Publish
   ```

   On Linux/macOS: `./scripts/publish.sh` (dry-run) or `./scripts/publish.sh --publish`.

   See [docs/PUBLISHING.md](docs/PUBLISHING.md).