# Installing JZero v0.2.0

JZero ships the **`jzero-aot`** compiler CLI and optional **`jzero-aot-lsp`** language server.

## Prebuilt binaries (Java / ops teams)

Download the latest assets for your OS from **[GitHub Releases](https://github.com/rabbittrix/jzero/releases)** (`v0.2.0` or newer):

| Platform | Archive | Binaries inside |
|----------|---------|-----------------|
| Windows x64 | `jzero-x86_64-pc-windows-msvc.zip` | `jzero-aot.exe`, `jzero-aot-lsp.exe` |
| Linux x64 | `jzero-x86_64-unknown-linux-gnu.tar.gz` | `jzero-aot`, `jzero-aot-lsp` |
| macOS ARM64 | `jzero-aarch64-apple-darwin.tar.gz` | `jzero-aot`, `jzero-aot-lsp` |

Verify checksums using the `.sha256` files next to each archive.

**Windows:** add the folder containing `jzero-aot.exe` to your `PATH`, then:

```powershell
jzero-aot --help
jzero-aot check path\to\HelloWorld.java
```

## Rust developers (crates.io)

```bash
rustup update stable   # MSRV 1.88+; repo pins a newer toolchain in rust-toolchain.toml
cargo install jzero-aot-cli
jzero-aot --version
```

Optional LSP:

```bash
cargo install jzero-aot-lsp
```

Crates use the **`jzero-aot-*`** prefix on [crates.io](https://crates.io).

## Linking compiled Java binaries

When you run `jzero-aot compile … -o app.exe`, JZero emits a Cranelift object file and invokes a **host linker** (`clang`, MSVC `link`, or `rust-lld`).

### Windows

This repository sets [`.cargo/config.toml`](../.cargo/config.toml) to use **`rust-lld`** when you build JZero from source with Cargo on `x86_64-pc-windows-msvc`.

For **end-user** `jzero-aot compile` on Windows:

- Often works with **rust-lld** if it is on `PATH` (shipped with Rust: `%USERPROFILE%\.rustup\toolchains\stable-x86_64-pc-windows-msvc\lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe`).
- If linking fails, install **[Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)** (MSVC `link`) or [LLVM](https://releases.llvm.org/) (`clang` on `PATH`).

Advanced scenarios (thin/fat LTO, some dylib hot-reload links) may **require** a full MSVC or Clang toolchain even when the prebuilt CLI runs.

### Linux / macOS

Install `clang` or `gcc` (`build-essential` on Debian/Ubuntu, Xcode CLT on macOS).

## Scope reminder

See [CONTRACT.md](../CONTRACT.md). JZero **0.2.0** is early production for the **CONTRACT Java subset**—not a drop-in JVM or Spring Boot replacement.