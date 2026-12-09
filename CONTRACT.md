# JZero compiler — execution contract (Phase 1)

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

## Core principles

1. **Direct views** — Compiled code may access owned buffers via views (owner, offset, extent, rights). Valid views compile to direct loads/stores when effects preserve invariants.
2. **Memory facts** — Ownership, lifetimes, and aliasing proved at compile time; runtime receives obligations, not rediscovery work.
3. **Recoverable transitions** — Guards before mutation; continuations preserve state when compiled paths defer to dynamic fallbacks (migration era).
4. **AOT plans** — Offline optimization with target-specific variants; metadata binds to final symbol identities after link.

---

## Supported Java subset (Phase 1 target)

### Allowed features

- **Primitive types**: `byte`, `short`, `int`, `long`, `float`, `double`, `boolean`, `char`
- **String**: Immutable, represented as UTF-8 byte slice view
- **Classes**: Single inheritance, no interfaces (Phase 1)
- **Methods**: Static and instance methods, no overloading (Phase 1)
- **Control flow**: `if`, `else`, `while`, `for`, `return`, `break`, `continue`
- **Arrays**: Fixed-size arrays with bounds checking
- **Annotations**: `@JZeroService`, `@ZeroCopy`, `@ArenaScope`

### Forbidden features (Phase 1)

- Reflection
- Dynamic class loading
- Serialization frameworks
- Null (use `Option<T>` pattern)
- Multiple inheritance
- Generics (use concrete types)
- Lambdas (use method references)
- Exceptions (use `Result<T, E>` pattern)
- Finalizers
- Synchronized blocks

### Memory model

- All objects allocated in request-scoped arenas
- No garbage collection
- Zero-copy buffer views for I/O
- Stack allocation for escape-analyzed objects

### Threading model

- M:N green threads (fibers)
- No OS thread creation from user code
- Async I/O via io_uring (Linux) / IOCP (Windows) when runtime features are enabled

### Interoperability

- Call existing Java libraries via FFI stubs (**Phase 2**)
- One-way compilation: native binaries are not invoked from a JVM

---

## Bootstrap subset (toolchain v0.1 today)

The compiler pipeline currently implements a minimal path to native code while the Phase 1 language above is expanded crate by crate.

**Compiles today:**

- One `public class` per file, file name matches class name
- `public static void main(String[] args)` entry
- `System.out.println` with a single string literal argument
- UTF-8 source on disk

**Not wired in the toolchain yet** (listed in the Phase 1 target above): primitives in expressions, control flow, arrays, annotations, full method bodies, arena/runtime integration in codegen.

JSP extraction is a separate tool (`jzero-jsp`); see [docs/migration-guide/README.md](docs/migration-guide/README.md).

---

## Null, exceptions, and errors

- References map to `Option`-like IR; no Java `null` in generated code.
- No checked exceptions; recoverable failures use `Result<T, E>` lowering (as phases land).
- CLI parse/type errors use `ariadne` diagnostics (`jzero check` / `jzero compile`).

## Object layout (planned)

Structural shadow classes: fixed field order, minimal header, stack allocation when escape analysis proves local lifetime.

## Debugging

- CLI: `RUST_LOG=debug` with `tracing-subscriber`
- Dev-profile binaries link against the platform C library for Phase 1 `println` smoke tests
- Full debug symbols and stack traces: later roadmap phase (see [ROADMAP.md](ROADMAP.md))