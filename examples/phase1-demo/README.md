# Phase 1b demo

`Phase1Demo.java` exercises arrays, loops, static calls, and `@JZeroService`.

`JZeroService.java`, `ZeroCopy.java`, and `ArenaScope.java` are **SOURCE-retention stubs** so Java IDEs resolve annotations. They are not required for `jzero-aot compile` (the compiler matches annotation names in the parser).

```bash
cargo run -p jzero-aot-cli -- check examples/phase1-demo/Phase1Demo.java
cargo run -p jzero-aot-cli --release -- compile examples/phase1-demo/Phase1Demo.java -o phase1-demo
```

If the IDE still marks `@JZeroService` unknown, add this folder as a Java source root (same default package as the demo).