# Phase 1b demo

`Phase1Demo.java` exercises arrays, loops, static calls, and `@JZeroService`.

Shared annotation stubs live in [`../jzero-stubs/`](../jzero-stubs/) (see [`../README.md`](../README.md)). `jzero-aot compile` only needs annotation names in source, not those files on disk.

```bash
cargo run -p jzero-aot-cli -- check examples/phase1-demo/Phase1Demo.java
cargo run -p jzero-aot-cli --release -- compile examples/phase1-demo/Phase1Demo.java -o phase1-demo
```

If the IDE still marks `@JZeroService` unknown, add this folder as a Java source root (same default package as the demo).