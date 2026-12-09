# JZero compiler — JSP migration guide

**Author:** Roberto de Souza ([rabbittrix@hotmail.com](mailto:rabbittrix@hotmail.com))

1. Run `jzero-jsp` on `.jsp` files (Phase 4) to extract scriptlets and EL.
2. Compile extracted services with the JZero compiler: `jzero compile`.
3. Serve templates separately from AOT binaries.

See `Instructions.md` for before/after examples.