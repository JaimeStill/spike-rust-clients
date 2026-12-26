# ropus, patched to hold no unsafe code

What decodes Opus, of [ropus](https://crates.io/crates/ropus) 0.14.0, a port of `libopus` to Rust, under its own
license, BSD-3 ([LICENSE](LICENSE)). `native-sound` is its one caller, and names it by its
path, so that no workspace can build the published one by leaving a patch out.

**What is ours:** the commit that first adds this file is the whole patch, over the commit before it, which holds the
published source without its encoder, its multistream decoder, the high-level interface over both, and its tests. A later
one takes out its two features, `unstable-internals` and `trace-silk-encode`, with the code that only they built.

- The hot loops of the published crate index without a check, by three macros used in some 220 places (`uc`, `uc_mut`,
  `uc_set` in `src/lib.rs`). Here they check, so a bad index is a panic, which `native-sound` catches.
- What made a box from zeroed memory is gone, or is `Box::new`; so is one public function that nothing calls.
- `#![forbid(unsafe_code)]` in `src/lib.rs` keeps it so. `wide`, which it adds numbers with, has unsafe code of its own.

**Why:** a file is a stranger's, and the app holds a person's drafts. An index past the end, unchecked, is memory read or
written at a stranger's word, and nothing could catch it.

**What it costs:** 248 times real time against 264, in release, on 22 s of music. It gives the same samples, bit for bit,
as the published one, for the samples and for 120,000 packets that were changed or random
(`context/journal/2026-12-26-m3-sound.md`).

**Who owns it:** this repository, until it goes. cargo-deny reads its license, but asks for no advisories on a crate that
isn't from a registry, so `scripts/check/deps.sh` looks for them. What upstream changes is followed by hand (issue 255).

**When it goes:** when a published version decodes with no unsafe code, or `symphonia` has an Opus decoder.
