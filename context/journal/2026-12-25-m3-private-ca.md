# 2026-12-25: a Mikoshi behind a private certificate authority (X7)

The people this client is for reach their Mikoshi inside a network whose certificates are signed by an authority that only
their own systems trust. The client went by the system's trust before this. What it lacked was the words, and the evidence.

## What it does now

- **A refused certificate is an error of its own,** `Error::Untrusted` in `native-core`, with why: an authority nobody
  trusts, another name, expired, not yet valid, out of date where the system doesn't say on which side, or another
  reason. `mikoshi_domain::error` says what happened and what to do, in two sentences.
- **What the library says** may hold the service's address. It shows once, under the banner's "Why:", and `in_log` and `Debug` leave
  it out. The verifier writes its own words by the `log` crate, for which this program installs no logger.
- **It is no lost connection.** A stream tells of it at once, with no "Reconnecting…" before it, and rests as long as
  its longest delay, 30 s. The banner says the reason in place of "Live updates have stopped". A write that meets one is said
  not to have been done. Once the certificate is renewed, Try again, or the next try, reads on in the same client.
  Another authority that answers for the service a while, as a hotel's page does, isn't the end: the stream comes back
  by itself.
- **Nothing switches the check off, or adds to it.** The refusal test on each system holds that. Beside it, each `deny.toml`
  refuses rustls, and what carries it, to any crate but `native-http` and the fixture, and Clippy refuses in `native-http` the
  calls that say whom to trust.

## What a person reads

| | |
|---|---|
| Authority | This system doesn't trust the authority that signed the service's certificate, so this client didn't connect. Ask whoever runs the service, or your own IT, to have that authority added to this system. (On Linux: ", and then start this client again.") |
| Name | The certificate that was shown is for another address than the one this client was given, so it didn't connect. The address may be mistyped, or somebody else may be answering. |
| Expired | The service's certificate has expired, so this client didn't connect. Ask whoever runs the service to renew it, or see whether this system's clock is right. |
| Not yet valid | The service's certificate isn't valid yet, so this client didn't connect. See whether this system's clock is right, or ask whoever runs the service. |
| Either (Windows, macOS) | The service's certificate has expired or isn't valid yet, so this client didn't connect. Ask whoever runs the service to renew it, or see whether this system's clock is right. |

## Evidence on each system

One test, `trust::an_authority_that_the_system_comes_to_trust_is_read_until_it_is_taken_out_again` in `mikoshi-domain`, run by
`scripts/check/trust.sh` as a step of CI's `test` job on each desktop. It makes an authority for `localhost`, in memory, and is
refused; has the system trust it; reads the tree, an item, and two events of one stream that stays open, by GETs alone; is
refused for another name, an expired certificate and one not yet valid, with nothing sent after the handshake each time;
reads on once a certificate is renewed; and is refused again once the authority is taken out.

| System | How a runner trusts it | A client open before | Run |
|---|---|---|---|
| Ubuntu (`ubuntu-latest`) | `update-ca-certificates` | refused until started again | 51892797627, passed |
| Windows (`windows-latest`) | `certutil -addstore Root` | reads at once | 51892797627, passed at its second attempt |
| macOS 26 (`macos-latest`) | `sudo security add-trusted-cert -d` | reads at once | 51892797627, passed |

- **Windows' first attempt in that run failed before this test,** as another test's process ended with an abort after it had
  passed: [issue 246](https://github.com/JaimeStill/spike-rust-clients/issues/246), mended in a pull request of its own
  ([its journal](2026-12-26-m3-way-out.md)). This test passed on
  Windows in run 51889079876 too.
- **The test changes a store on a GitHub-hosted runner alone.** It asks for `GITHUB_ACTIONS`, `RUNNER_ENVIRONMENT=github-hosted`,
  and a variable that its script sets, and ends otherwise. On a person's Linux, a second test names a store for its own process.
- **macOS took three pushes.** The way that much of CI uses, a change of the right `com.apple.trust-settings.admin` first, is refused on
  macOS 26 (`NO (-60005)`), and isn't needed there: `sudo` alone may add. To take the trust setting out didn't
  end within 60 s, as where it waits for a person, so the test deletes the certificate from the keychain, after which it is refused.
- **macOS gave a wrong word that the test found:** it says that a certificate which isn't valid yet has expired (`-67818`). The
  client believed it. It says there now, as on Windows, that it is one or the other.

## By hand, on this machine

The real app, read only, on the experiment's own Mikoshi through a relay (`native-fixture`'s example `private`), the
authority trusted by `SSL_CERT_FILE` for that one process: the tree, an item, a search with 31 matches, and Signals
"Reading live" (`.state/shots/app-private/x7-{tree,item,search,signals}/1280-light.png`). Refused, with the words above:
`.state/shots/app/x7-untrusted/`, the same at 390 (`x7-untrusted-390/`), and `.state/shots/app-private/x7-{before,later,mikoshi.test}/`.
No log of these runs holds the address. No store of the machine or the account was changed.

## Faults planted

Each was seen by its test: every refusal taken for a lost connection, and a stream that tries it again as a break (`tls::*` in
`native-http`); a wrong name told as another reason, and Linux told of no restart (`trust::*`); the banner's old sentence
(`telling::a_certificate_that_the_system_refuses_*`); such a write said to be in doubt (`failing::a_write_that_was_refused_*`); the
technical words lost (`error::every_error_of_the_service_*`). The test on the runners' own store runs there alone, so none was planted for it.

Refused by the check, each by its own reason: rustls, hyper-rustls or tokio-rustls added to `native-catalog` and to
`mikoshi-domain` (cargo-deny); a root store or a WebPKI verifier of one's own, and a configuration made elsewhere, in
`native-http` (Clippy). And seen by its test: a refused certificate's rest as short as after any last try
(`tls::a_stream_tells_of_*`), a rest that only a person ends (`trust::an_authority_in_the_store_*`), and the address left in `Debug` (`tls::a_service_nobody_vouches_for_*`).

CI's macOS and Windows jobs failed once on a helper that only the Linux test calls, dead code there (run 51927590803), which the whole
check on Linux had passed. `scripts/check/targets.sh` runs Clippy for both systems now, on the machine at hand, and refused that same
fault when it was put back.

## What stays open

- The sentence shows as often as something failed to be read: in the banner, the tree, and the view.
- Android and iOS: what they need is in [hosts](../../docs/hosts.md), and nothing of it is tried.
- An authority between the service's and the root: one that the service sends is trusted, and a missing one reads as an
  unknown authority (the tester, on Linux: `.state/shots/vca/start-chain/`, `start-nochain/`).
- Not tried: a revoked certificate, a store run by a company's own tools, a person's own Mac or Windows machine, and
  Arch's and Fedora's `trust anchor`.
