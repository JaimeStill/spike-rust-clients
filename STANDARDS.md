# spike-rust-clients standards

The judgement calls a reviewer applies, beyond what `mise run check` enforces. Principles are cited
from the [architecture](https://github.com/standards-lab/architecture) repository.

A candidate becomes a rule of the draft standard only with linked code here that shows it held
repeatedly. One that fails stays listed, with the reason.

## Proven elsewhere

`docproc`'s Rust tools already follow these.

- Edition 2024. The toolchain is pinned in `mise.toml`, and every version is current. An exact
  pin states its reason beside it.
- Clippy's warnings fail the check. `allow_attributes_without_reason` and
  `undocumented_unsafe_blocks` are denied.
- Release builds keep `overflow-checks`.
- Every crate and module opens with `//!` documentation, and every public item is documented. A
  comment is one of the five kinds `architecture/principles/comments.md` names; any other goes.
- One typed fault per boundary, turned into an outcome a person sees in exactly one place.
- A dependency joins only when it is maintained and freely licensed. A workaround for its gap is
  owned and tested here.

## Candidates

| # | Candidate | Status | Evidence |
|---|-----------|--------|----------|
| C1 | Each layer is a crate, so Cargo refuses an upward import. Versions and lints are declared once, in the workspace | Testing | |
| C2 | One composition root builds everything and passes plain values down: no globals, no injection framework | Testing | |
| C3 | An entity can't hold an invalid state: distinct id types, enums for states, outside data parsed once at the edge | Testing | |
| C4 | A domain service is one struct per domain, its queries and commands kept distinct | Testing | |
| C5 | A trait only where two real implementations exist, declared by the crate that consumes it | Testing | |
| C6 | A constructor takes at most four required inputs, then one options struct with `Default`; no builders | Testing | |
| C7 | One error enum per library crate; no catch-all error type in a library; no `unwrap` or `expect` outside tests without a stated invariant | Testing | |
| C8 | The composition root owns the async runtime; every task has an owner and a way to cancel it; the UI thread never blocks | Testing | |
| C9 | `unsafe` is denied workspace-wide, and allowed in a platform shell alone, with its `// SAFETY:` reason | Testing | |
| C10 | Public behavior is tested from `tests/`; an in-module test only for a private algorithm | Testing | |

## Native clients

These are candidates too, settled by the framework decision and the slices after it.

| # | Candidate | Status | Evidence |
|---|-----------|--------|----------|
| N1 | Only the component and app crates name the UI framework | Testing | |
| N2 | View state is plain data in a crate with no UI framework, and is tested there | Testing | |
| N3 | Every screen and state opens directly, in development builds, for captures and tests | Testing | |
| N4 | Every control is reachable by keyboard and named in the accessibility tree, where the framework has one | Testing | |
| N5 | One layout adapts from 390px to desktop widths | Testing | |
| N6 | Each layer of the client SDK is one crate. No type of the crate beneath it appears in its public interface, re-exports included, except those it lists, each with what a replacement would change. The widget model is let through to components by design. Each layer has tests in its own types, with random inputs, that a replacement must pass | Testing | `bakeoff/own`: two swaps each stayed in one source file; the tree let its crate through; tests passed on a swap that drew italics wrong. **Fails for egui**, which is window, drawing, text, focus, and accessibility in one ([0002](context/decisions/0002-foundation.md)), so it governs our own modules |
