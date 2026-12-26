# 0005: HTTP on hyper and Tokio, behind our own client

Settled on 2026-12-19 by the lead session, after `architect-reviewer` challenged it. `core-engineer`
proposed it with the first slice of `native-sdk`.

Since step 5 of [0008](0008-foundation-corrections.md), `native-sdk` is two crates: `native-core`, the requests and
answers as plain data, and `native-http`, which this record is about and where `transport.rs` and `runtime.rs` are.

`native-sdk` sends requests with hyper, on Tokio, over rustls. TLS trusts what the operating system
trusts. No type of theirs is public: the HTTP and TLS libraries are named in `src/transport.rs` alone,
and Tokio in `src/runtime.rs` alone.

## What was compared

How many crates each compiles into a build, itself not counted. Every one passes `cargo deny` with this
repository's `deny.toml`.

| | Linux | Windows | macOS | Android |
|---|---|---|---|---|
| **hyper, hyper-util, hyper-rustls, aws-lc-rs** (`native-sdk`, whole) | 50 | 50 | 53 | 60 |
| reqwest 0.13, default features | 94 | 98 | 97 | 101 |
| reqwest 0.13, `rustls` alone | 80 | 80 | 82 | 90 |
| reqwest 0.13, `native-tls` alone | 78 | 74 | 82 | 78 |
| ureq 3.6, `rustls` and `platform-verifier` | 23 | 23 | 27 | 38 |

Each count is this command, run in a package that depends on the candidate and, for reqwest, on Tokio
with `rt-multi-thread`, `net`, and `time`:

```sh
cargo tree -e normal --prefix none --no-dedupe --target TARGET | tail -n +2 | sort -u | wc -l
```

The targets are `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`, and
`aarch64-linux-android`.

## Why this one

- **Cancelling works everywhere.** Dropping a future closes its connection, also while it waits for an
  answer to begin. The service depends on it: a client that disconnects is how an answer stops
  (`docs/chat.md`, "A client that disconnects ends the answer"). reqwest cancels the same way, so this
  separates the choice from ureq alone.
- **Little is left to turn off.** It follows no redirect, reads no proxy setting, and keeps no cookies.
  hyper-util sends a request again only when a kept connection turns out dead before any of it was
  written (`retry_canceled_requests`), and a test holds that a write is never sent twice once it was.
- **The code it costs is small:** `transport.rs` and `runtime.rs`, about 330 lines with their comments.

## Why not the others

- **reqwest** is hyper with more around it. It adds 30 crates, many of them for international
  domain names in URLs, and brings redirects, proxies, and cookies this client would turn off.
- **ureq** has the fewest crates by far and needs no async runtime, so it was tried. It blocks a thread
  for each request. A short `timeout_per_read` lets a thread notice a cancel between two reads of a
  stream, and a probe showed the stream goes on after it. But the same setting covers the wait for the
  headers, so with one short enough to cancel by, the probe's answer that took 300 ms to begin failed.
  Without it, an abandoned search or a message just sent can't be called back.
- **The system's own TLS library** means OpenSSL on Linux and Android, and Android's has no trust store.
- **ring** instead of aws-lc-rs built in 11 seconds where this takes 23, and rustls deprecated it in
  0.23.48 for want of post-quantum key exchange.

## What we accept

- **HTTP/1.1 only.** Each open stream holds a connection, and nothing here limits how many. HTTP/2 is a
  feature to turn on if a proxy ever needs it.
- **No proxy support.** The browser has it, and this client doesn't until someone needs it.
- **No plain `http://` to another machine,** unless `Options::allow_plain_http` says so.
- **Our own URL joining.** Ids are percent-encoded by 10 lines of ours. A host name has to be ASCII.
- **A C compiler at build time,** for aws-lc-rs, which also ships prebuilt assembly for Windows.
- **Android needs a hand from its shell.** The platform verifier calls Java, so the app package includes
  its small Kotlin part, and the shell passes it the Java context before the first client is made.
  Without that, it panics. M4 builds it, and nothing here has been compiled for Android.
- **Each system has a verifier of its own.** One test has each desktop system trust an authority made for the run, on
  CI's runners (`trust` in `mikoshi-domain`'s tests, 2026-12-25). Android and iOS wait for M4 ([hosts](../hosts.md)).

## What a replacement would change

`transport.rs`, and `runtime.rs` if the runtime goes too. The tests speak to a service over loopback in
this crate's types only, so they are what a replacement has to pass.

## What reverses it

- A deployment that can only be reached through a system proxy.
- An ingress that needs HTTP/2, if turning the feature on isn't enough.
- hyper-util retiring `client::legacy`, which holds the connection pool used here.
