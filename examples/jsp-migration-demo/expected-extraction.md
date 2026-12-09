# What JZero extracts from this demo (Phase 4 target)

The `.jsp` files are **intentionally entangled**: HTML, scriptlets, EL, taglibs, and includes share `page` / `request` / `session` / `application` scope. The migrator’s job is to peel imperative Java into compilable services, not to “run JSP on the metal.”

## Coupling patterns in this tree

| Pattern | Where | Extracted to (target) |
|---------|--------|------------------------|
| Static include (`<%@ include %>`) | `welcome.jsp` + `_fragments/*.jspf` | Single `WelcomeViewModel` builder; fragments become private methods |
| Dynamic include (`<jsp:include>`) | `includes/recent-orders.jsp` | `RecentOrdersPartial.render(...)` |
| Session + application bootstrap | `welcome.jsp`, `session-guard.jspf` | `WelcomeService.resolveTenantAndUser(...)` |
| Service calls in scriptlet | `userService`, `orderService` | Constructor-injected collaborators on `@JZeroService` class |
| EL + scriptlet duplication | `${user.email}` vs `user.getName()` | One typed view model; templates stay external |
| JSTL (`c:forEach`, `c:if`) | `welcome.jsp` | Data prepared in Java; loop unrolled or native template binding later |
| `jsp:useBean` / `setProperty` | `welcome.jsp` | Plain `ShoppingCart` field on session DTO |
| Error page | `error.jsp` | `errorHandler` entry in native HTTP layer (out of band) |

## Scan this tree

```bash
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo --scan
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo/welcome.jsp --json
```

The migrator tokenizes `<%` / `<%=` / `<%@`, merges static includes, scans `.jspf`, and reports `logic_extraction_score` (CI threshold ≥ 0.85 on `welcome.jsp`). Use `--emit-dir` to write `WelcomeExtracted.java` skeletons for hand-editing into `@JZeroService` classes.

## End state

```text
welcome.jsp  ──►  WelcomeService.java + RecentOrdersPartial.java
                       └── jzero-aot compile … -o welcome-svc
```

Markup can remain for a separate template engine or static export; **business rules** land in AOT binaries with no JVM.