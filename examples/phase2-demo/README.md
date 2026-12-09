# Phase 2 — arena scope & zero-copy views

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

| Program | What it shows |
|---------|----------------|
| `Phase2Demo.java` | `@ArenaScope` bump + `@ZeroCopy` parameters |
| `Phase2WireDemo.java` | `JZeroBuffers.bindFromAddress` maps a payload address into an `int[]` view (no wire literal in the bind) |

```powershell
cargo run -p jzero-aot-cli --release -- compile examples/phase2-demo/Phase2Demo.java -o phase2.exe
.\phase2.exe
# Phase 2 arena ok
```

See [CONTRACT.md](../../CONTRACT.md) and [ROADMAP.md](../../ROADMAP.md).