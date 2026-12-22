# 0003: Which licenses a dependency may carry

Settled with Jaime on 2026-12-19. Replaces the license line of
[0001](0001-scope-and-licensing.md), which allowed permissive licenses only.

| Licenses | Rule | Why |
|---|---|---|
| MIT, Apache-2.0, BSD, and the others `deny.toml` lists | Allowed | Permissive |
| MPL-2.0 | Allowed for any crate | Its terms stay with its own files; the app keeps its own license |
| OFL-1.1 | Allowed for bundled fonts only | It covers the font, not the code beside it |
| LGPL, kept apart from the app | Allowed | The system's own library, or a file of its own beside the app that a person can replace. Its license stays with it (Jaime, 2026-12-22) |
| LGPL, built into the app | Refused | Static linking, Rust's default, means letting people relink the app: every LGPL crate, then |
| GPL, AGPL | Refused | They would reach the whole app |
| Royalty-bearing or commercial-only | Refused | Slint stays out |

A crate that offers a choice passes on its allowed option.

## What follows

- `deny.toml` still refuses LGPL, since what it reads is crates, which are built in. A C library that a crate binds isn't
  seen by it: who adds one says so here, with how it is kept apart. ALSA is the first. Such libraries are optional
  ([0010](0010-system-libraries.md)).
- A license isn't a patent's royalty. FFmpeg would be shipped by us, with its decoders' royalties: it stays out.
- `deny.toml` allows MPL-2.0 everywhere. OFL-1.1 is never in its general list: each crate that
  bundles a font gets its own exception there.
- Each package carries a generated third-party notices file, which says where to get the source of
  every MPL-2.0 crate, changed or not. Milestone M4 builds it.
- If we change an MPL-2.0 file, that file stays under MPL-2.0 and its source is published.

## Why it changed

The M1 screen found MPL-2.0 in GPUI, through three small crates, and in Dioxus Native, through its
CSS engine ([frameworks](../frameworks.md)). Naming crates one by one was rejected: the terms are
the same for each, and the list would change with every update.

This is an engineering reading, not legal advice.
