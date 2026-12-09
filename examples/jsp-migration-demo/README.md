# JSP migration demo (tightly coupled legacy)

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

This folder is a **deliberately ugly** storefront welcome flow: scriptlets, EL, JSTL, static/dynamic includes, beans, and session/application state in one view. It exists to stress **Phase 4** `jzero-jsp-migrator` and to show the payoff of extracting logic into `jzero-aot compile`-able Java.

| File | Role |
|------|------|
| [`welcome.jsp`](welcome.jsp) | Main page — services, loops, taglibs, includes |
| [`_fragments/`](_fragments/) | Static includes merged at compile time (shared scope) |
| [`includes/recent-orders.jsp`](includes/recent-orders.jsp) | Dynamic include with `jsp:param` |
| [`login.jsp`](login.jsp) | Redirect target when session has no user |
| [`error.jsp`](error.jsp) | `errorPage` handler |
| [`expected-extraction.md`](expected-extraction.md) | Mapping from JSP coupling → AOT services |

## Commands

```bash
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo/welcome.jsp --json
cargo run -p jzero-aot-cli -- jsp examples/jsp-migration-demo --scan
```

See also `CONTRACT.md` and [docs/migration-guide/README.md](../../docs/migration-guide/README.md).
