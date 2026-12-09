# JZero compiler architecture

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

## Pipeline

```
Java / JSP  →  Frontend  →  Middle-End  →  Backend (Cranelift)  →  Native binary
                lexer         IR (SSA)         object file
                parser        optimizations
                types         memory facts (planned)
```

### Frontend (`jzero-lexer`, `jzero-parser`, `jzero-ast`, `jzero-types`)

Source text becomes tokens, then an AST with spans. The type checker validates the supported subset and prepares for lowering.

### Middle-end (`jzero-ir`, `jzero-optimizer`)

Programs lower to SSA IR with basic blocks and instructions. Optimization passes (escape analysis, DCE, inlining, zero-copy buffers) plug in here as they land.

### Backend (`jzero-codegen`)

Cranelift generates machine code for the host triple (x86_64 Linux/Windows/macOS, AArch64 where supported).

### Runtime (`jzero-runtime`, `jzero-arena`, `jzero-scheduler`)

Minimal services: arena allocation, future green-thread scheduler, async I/O. Phase 1 binaries use the platform C library only for `write`/`exit` syscalls where needed.

## Execution contract

See [CONTRACT.md](CONTRACT.md). Compiler-proved memory facts and zero-copy views are threaded from IR through codegen metadata; the runtime avoids rediscovering what AOT already proved.

## Crate dependency graph

```
jzero-cli
  ├── jzero-parser → jzero-lexer, jzero-ast
  ├── jzero-types → jzero-ast
  ├── jzero-ir → jzero-ast
  ├── jzero-optimizer → jzero-ir
  └── jzero-codegen → jzero-ir, jzero-runtime (stubs)
```