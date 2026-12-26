# Local builds carry line tables alone (2026-12-26)

`debug = "line-tables-only"` stands in both workspaces' dev profile, where CI alone had it by a variable, which is gone.
A backtrace still names its lines. A debugger shows no variables until a build is made with `CARGO_PROFILE_DEV_DEBUG=true`:
`cargo build -v -p native-interface` showed `debuginfo=2` with it and `debuginfo=line-tables-only` without.

Measured once for each, on the second machine with 24 threads, at `22a9f26c`, in a target folder of its own: Clippy of both
workspaces, then all their tests built and run, then one public function added to a crate and what depends on it built
again. Memory is what the programs held of their own, sampled about twice a second.

| | Full | Line tables |
|---|---|---|
| The target folder | 36.2 GiB | 17.8 GiB |
| `mikoshi-app`, not stripped | 1,160 MB | 435 MB |
| Most memory, as the tests were built and run | 9.3 GiB | 6.2 GiB |
| The app after an edit in `native-interface`, twice | 5.2 s, 5.0 s | 2.2 s, 2.2 s |
| All of `mikoshi/`'s tests built after that | 12.6 s, 9.2 s | 4.0 s, 3.9 s |
| The app after an edit in `mikoshi-screens`, twice | 3.3 s, 2.0 s | 2.2 s, 1.4 s |
| All of `mikoshi/`'s tests built after that | 5.0 s, 4.1 s | 4.0 s, 3.0 s |

The time of the cold build isn't compared: 402 s against 185 s, but another check ran beside the first. The laptop, with
fewer threads and less memory, wasn't measured.
