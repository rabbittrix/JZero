# Publishing to crates.io

The names `jzero-ast`, `jzero-lexer`, `jzero-parser`, and similar are already used on crates.io by a different bytecode-VM “Jzero” project. **This workspace publishes as `jzero-aot-*`** (AOT Java-to-native compiler) while keeping Rust library names (`jzero_ast`, `jzero_lexer`, …) unchanged in code.

## One-time setup

1. Create a [crates.io](https://crates.io) account.
2. `cargo login` with an API token from [crates.io/settings/tokens](https://crates.io/settings/tokens).
3. Confirm names `jzero-aot-*` are free: `cargo search jzero-aot`.

## Prepare packages

```powershell
.\scripts\sync-publish-assets.ps1
```

## Dry run (default)

```powershell
.\scripts\publish.ps1
# or: .\scripts\publish-crates.ps1 -DryRun
```

```bash
./scripts/publish.sh              # dry-run
./scripts/publish.sh --publish    # upload (see rate limits below)
./scripts/publish.sh --publish --from jzero-aot-verify   # resume after 429
```

Asset sync on Linux/macOS uses [`scripts/sync-publish-assets.sh`](../scripts/sync-publish-assets.sh) (no PowerShell required).

## Publish (dependency order, maintainer only)

Run after the GitHub Release workflow for the matching tag is green.

```powershell
.\scripts\publish.ps1 -Publish
# or: .\scripts\publish-crates.ps1
```

Crates.io rate-limits new crate uploads. The script waits 15 seconds between crates; if you get HTTP 429, wait until the time shown in the error ([rate limits](https://crates.io/docs/rate-limits)), then resume from the first crate that is not on [crates.io](https://crates.io) yet:

```powershell
cargo search jzero-aot
cargo publish -p jzero-aot-ir --allow-dirty   # example resume point
```

## Install the CLI from crates.io

```bash
cargo install jzero-aot-cli
jzero-aot compile examples/hello-world/HelloWorld.java -o hello
```

Local development still uses folder names `crates/jzero-cli` and `cargo run -p jzero-aot-cli`.

## Workspace note

Root `Cargo.toml` `[workspace.dependencies]` uses keys like `jzero-ast` with `package = "jzero-aot-ast"` so members keep `jzero-ast = { workspace = true }` while crates.io sees the `jzero-aot-*` package names.