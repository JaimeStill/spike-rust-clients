# 0005: HTTP on hyper and Tokio, behind our own client

**Proposed** on 2026-12-19 by `core-engineer`, with the first slice of `native-sdk`. The lead session
decides it.

`native-sdk` sends requests with hyper, on Tokio, over rustls. TLS trusts what the operating system
trusts. No type of theirs is public: the HTTP and TLS libraries are named in `src/transport.rs` alone,
and Tokio in `src/runtime.rs` alone.

## What was compared

Crates a Linux, Windows, macOS, and Android build compiles in, counted with
`cargo tree -e normal --target T`. The candidates' counts include a small package of their own. Every
one passes `cargo deny` with this repository's `deny.toml`.

| | Linux | Windows | macOS | Android |
|---|---|---|---|---|
| **hyper, hyper-util, hyper-rustls, aws-lc-rs** (this crate, whole) | 51 | 51 | 54 | 61 |
| reqwest 0.13, default features | 95 | 99 | 98 | 102 |
| reqwest 0.13, rustls, the rest off | 82 | 82 | 84 | 91 |
| reqwest 0.13, the system's own TLS library | 79 | 75 | 83 | 79 |
| ureq 3.6, rustls | 28 | 27 | 31 | 41 |

## Why this one

- **Cancelling works everywhere.** Dropping a future closes its connection, also while it waits for an
  answer to begin. The service depends on it: a client that disconnects is how an answer stops
  (`docs/chat.md`, "A client that disconnects ends the answer").
- **Little is left to turn off.** It follows no redirect, reads no proxy setting, and keeps no cookies.
  It sends a request again only when the connection died before any of it was written.
- **The code it costs is small:** `transport.rs` and `runtime.rs`, about 260 lines with their comments.

## Why not the others

- **reqwest** is hyper with more around it. It adds about 30 crates, most of them for international
  domain names in URLs, and a process-wide TLS provider unless the TLS setup is passed in untyped, which
  its own documentation calls brittle.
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
- **Our own URL joining.** Ids are percent-encoded by 10 lines of ours. A host name has to be ASCII.
- **A C compiler at build time,** for aws-lc-rs, which also ships prebuilt assembly for Windows.
- **Android needs a hand from its shell.** The platform verifier calls Java, so the app package includes
  its small Kotlin part, and the shell passes it the Java context before the first client is made.
  Without that, it panics. M4 builds it, and nothing here has been compiled for Android.

## What a replacement would change

`transport.rs`, and `runtime.rs` if the runtime goes too. The tests speak to a service over loopback in
this crate's types only, so they are what a replacement has to pass.
