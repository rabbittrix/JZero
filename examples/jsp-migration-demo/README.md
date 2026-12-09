# JZero compiler — JSP migration demo

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

Planned for Phase 4 with `jzero-jsp-migrator`. See `CONTRACT.md` and `docs/migration-guide/README.md`.

```bash
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo/welcome.jsp --json
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo --scan
```