# JZero examples

## Java demos and the IDE

JZero AOT only needs annotation **names** in source (`@JZeroService`, `@ZeroCopy`, …). The compiler does not load a JDK classpath from these folders.

The Java language server **does** need definitions, and it breaks if:

1. **Duplicate types** — the same `JZeroService.java` copied into every demo folder while all demos share one workspace classpath (red squiggles on `examples/`).
2. **Missing source roots** — folders not listed in [`.vscode/settings.json`](../.vscode/settings.json) `java.project.sourcePaths`.

**Layout:**

| Path | Role |
|------|------|
| [`jzero-stubs/`](jzero-stubs/) | **One** copy of shared annotations + `JZeroBuffers` / `JZeroSimd` stubs |
| `phase1-demo/`, `phase2-demo/`, `phase3-demo/`, `kafka-consumer/java/` | Demo sources only (no duplicate stubs) |
| [`hello-world/`](hello-world/) | Phase 1a bootstrap |
| [`jsp-migration-demo/`](jsp-migration-demo/) | JSP tree (`jzero jsp …`) — not on the Java classpath |

After changing stubs or roots: **Java: Clean Java Language Server Workspace** (Command Palette), then reload the window.

## Demos

| Folder | Purpose |
|--------|---------|
| `hello-world/` | Phase 1a bootstrap |
| `phase1-demo/` | Phase 1b language subset |
| `phase2-demo/` | Arena + `@ZeroCopy` + wire bind |
| `phase3-demo/` | Cranelift speed + `JZeroSimd.vectorSum` |
| `jsp-migration-demo/` | Phase 4 JSP extraction stress tree |
| `kafka-consumer/` | KRaft ingest + AOT hot path (Rust host under `host/`) |
| `http-demo/` | Phase 5 HTTP/1.1 smoke + `HealthService_ping` AOT link |