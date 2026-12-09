# VS Code / Cursor extension (Phase 6)

Wires `jzero-aot-lsp` to Java files in a JZero workspace.

## Install (local)

```powershell
cd editors/vscode-jzero
npm install
```

Then **Extensions: Install from VSIX** or run **Developer: Install Extension from Location** and pick this folder.

Or add to user `settings.json`:

```json
"jzero.lsp.path": "J:/JZero/target/release/jzero-aot-lsp.exe"
```

Build the server:

```powershell
cargo build -p jzero-aot-lsp --release
```

## Features

- Parse + type-check diagnostics (`jzero` source)
- Hover on `@JZeroService`, `@ZeroCopy`, `@ArenaScope`, keywords
- Completion for annotations, keywords, `main` snippet
- Document outline (class + methods)