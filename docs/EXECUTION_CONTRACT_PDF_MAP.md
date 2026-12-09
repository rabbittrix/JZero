# Execution contract ↔ “Why not Wasm” PDF map

**Author:** Roberto de Souza

The JZero [CONTRACT.md](../CONTRACT.md) core principles come from the supplemental design argument *Why not Wasm* (EKO execution contract, October 2026). That document targets **browser Typed/Script boundaries**; JZero maps the same ideas onto **AOT Java → native**. This table says what to implement when.

| PDF theme | CONTRACT principle | JZero phase | Phase 1b work |
|-----------|-------------------|-------------|----------------|
| §5.1 Direct views of owned data | Direct views | 2 (@ZeroCopy, buffer I/O) | `@ZeroCopy int[]` param ABI; external byte mapping in Phase 5 |
| §5.2 Memory facts at runtime | Memory facts | 2 (escape, arenas in codegen) | `@ArenaScope` bump; reject array returns; reject `null` |
| §5.3 Call / completion vocabulary | (runtime ABI) | 5 | `Result` / traps later; `return` only |
| §5.4 Recoverable Script ↔ Typed | Recoverable transitions | 4–5 (JSP / JVM migration) | N/A (no JVM in binary) |
| §5.5 AOT plans, target variants | AOT plans | 7 | Cranelift object only |
| §4.2 Admission rules (numbers, booleans, typed arrays, static calls) | Java subset table | **1b** | Primitives, bounds-checked arrays, static methods, `if`/`while`/`for` |
| §4.2 `any` / dynamic metaprogramming | Forbidden in Phase 1 | **1b** | Parse errors or type errors |
| Wasm as encoding | N/A (JZero uses Cranelift native) | — | SSA IR + object file, not Wasm wire format |

**Takeaway:** Phase 1b implements the **operational admission** slice of the PDF (typed scalars, bounded arrays, static control flow). View leases, memory metadata in the artifact, and Script recovery stay on Phase 2+.