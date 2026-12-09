# JZero compiler execution contract

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

## Principles

1. **Direct views** — Compiled code may access owned buffers via views (owner, offset, extent, rights). Valid views compile to direct loads/stores when effects preserve invariants.
2. **Memory facts** — Ownership, lifetimes, and aliasing proved at compile time; runtime receives obligations, not rediscovery work.
3. **Recoverable transitions** — Guards before mutation; continuations preserve state when compiled paths defer to dynamic fallbacks (migration era).
4. **AOT plans** — Offline optimization with target-specific variants; metadata binds to final symbol identities after link.

## Phase 1 Java subset

Supported for compilation in v0.1:

- One `public class` per file, file name matches class name
- `public static void main(String[] args)` entry
- `System.out.println` with a single string literal argument
- Class-level structure only (no fields, no instance methods beyond unused stubs)
- ASCII source, UTF-8 on disk
- No packages, imports, generics, arrays usage in `main`, reflection, or exceptions

Explicitly **not** in Phase 1:

- Full Java type system, `null`, boxing, synchronized, threads
- JNI / FFI to arbitrary Java libraries
- JSP (see `jzero-jsp-migrator` roadmap)

## Null and `Option`

Future phases map reference types to `Option`-like IR with explicit null checks; Phase 1 has no reference parameters beyond the ignored `args` parameter.

## Object layout (planned)

Structural shadow classes: fixed field order, minimal header, stack allocation when escape analysis proves local lifetime.

## Debugging

Phase 1: compile with `RUST_LOG` on the CLI; native binaries are unstripped in `dev` profile. Debug symbols and stack traces are Phase 8.