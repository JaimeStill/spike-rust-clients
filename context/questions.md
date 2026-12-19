# Questions for Jaime

Each has the default the work proceeds on. An answer moves to a decision record.

| # | Question | Default | Asked |
|---|----------|---------|-------|
| A1 | Can a Mac be reached over SSH, even for a few days? | No: macOS and iOS run on GitHub's runners only | 2026-12-19 |
| A2 | May `deny.toml` allow MPL-2.0 for named crates? GPUI needs three: `option-ext`, `dwrote`, and `cbindgen`, which only runs at build time. MPL-2.0 is copyleft per file: changes to those files must be shared, and the app keeps its own license. Dioxus Native needs 14, but it also has gaps in accessibility, so this asks for GPUI alone | No: [0001](decisions/0001-scope-and-licensing.md) says permissive only, so GPUI counts as failing the gate | 2026-12-19 |
