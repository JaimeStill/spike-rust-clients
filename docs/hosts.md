# Hosts

What each host environment expects of a program, concern by concern: the open standard where one exists, and the
host's published contract where none does. Candidate N8 in [STANDARDS.md](../STANDARDS.md) is the rule (Jaime,
2026-12-20).

| Concern | Linux | macOS | Windows | Android | iOS |
|---|---|---|---|---|---|
| Asked to stop (the lifecycle's probe) | SIGTERM, SIGINT, SIGHUP at logout | applicationShouldTerminate; sudden termination | WM_QUERYENDSESSION / WM_ENDSESSION; Restart Manager | onPause / onStop; process killed after | sceneDidEnterBackground; background time expires |
| Save state before | on the signal | on terminate | on end-session | onPause (no later guarantee) | on resign active / background |
| Folders | XDG base dirs | ~/Library/Application Support, Caches | %APPDATA%, %LOCALAPPDATA% | app-private storage | app container |
| Logs | journald (stderr under systemd) | unified logging (os_log) | Event Log / ETW | logcat | unified logging |
| Single instance | lock file + socket | the system keeps one; reopen event | named mutex / lock file | the system keeps one task | the system keeps one |
| Scheme, text size, motion | portal settings | NSAppearance, Dynamic Type n/a | registry / UISettings | Configuration | trait collection, Dynamic Type |
| Secrets | Secret Service | Keychain | Credential Manager | Keystore | Keychain |
| Whose certificates it trusts | The system's CA bundle, read once | Keychain trust settings, asked at each connection | The certificate store, asked at each connection | The system's store; a person's only where the app says so | The system's roots and those given full trust |
| Opening links and files | .desktop, xdg-open | Info.plist, open events | registry, activation | intents | URL schemes, universal links |
| Packaging | AppImage / Flatpak / .deb | .app bundle, signed | MSIX | APK / AAB | IPA, signed |

## A service behind a private authority

The client goes by what the system trusts, by `rustls-platform-verifier`, and has no setting, variable or button that
switches the check off or adds to whom it trusts. Where the system refuses a certificate, nothing is sent after the
handshake, and `mikoshi_domain::error` says why and what to do.

What holds that is the test of a refusal on each desktop system, in CI (`trust::*` in `mikoshi-domain`). Beside it, each
`deny.toml` lets `native-http` alone, and the fixture's relay, depend on rustls and what carries it, and Clippy refuses
in `native-http` the calls by which rustls or hyper-rustls is told whom to trust, and in the fixture any client of
rustls's. No other TLS library is let in.

| | An administrator adds an authority by | A client that is open |
|---|---|---|
| Debian, Ubuntu | a `.crt` in `/usr/local/share/ca-certificates/`, then `update-ca-certificates` | has to be started again |
| Arch, Fedora (not tried) | `trust anchor FILE` | the same, as trust is read alike there |
| macOS | a profile, or `sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain FILE` | needs nothing |
| Windows | group policy, or `certutil -addstore Root FILE` | needs nothing |

- **`SSL_CERT_FILE` and `SSL_CERT_DIR` replace the system's bundle on Linux, and don't add to it,** as in OpenSSL: a
  client started with them trusts what they name and nothing else. They are for one process, such as a test.
- **macOS 26, on GitHub's runner:** `sudo security add-trusted-cert -d` added the authority and asked nobody. It was
  `sudo security remove-trusted-cert -d` that didn't end within 60 s, as where it waits for a person. Deleting the
  certificate from the keychain, by `sudo security delete-certificate`, ends the trust too, and asks nobody.
- **A stream tries again rarely after a refused certificate,** each 30 s or a little more. On Linux no try reads the
  system's trust anew, but a hotel's page or a proxy that answered for the service may be gone by then.
- **A connection made while the authority was trusted goes on after that trust is withdrawn,** as in every client: a
  certificate is checked at the handshake. The next connection is refused, on Linux once the client is started again.
- **What each system tells apart:** Windows has one code for a certificate that has expired and one that isn't valid yet
  (`CERT_E_EXPIRED`), and macOS says of both that they expired (`-67818`, on macOS 26), so there the client says that it is
  one or the other. Linux tells them apart.
- **Android (M4):** an app for Android 7 or later doesn't trust an authority that a person added, unless its
  [network security configuration](https://developer.android.com/privacy-and-security/security-config) names
  `<certificates src="user" />` beside `src="system"` in its trust anchors. The verifier asks Android's own trust
  manager, so the package needs that file, and the verifier's Kotlin part ([0005](decisions/0005-transport.md)).
- **iOS (M4):** an authority from a profile that a person installed by hand counts for TLS only once they turn it on, in
  Settings, General, About, [Certificate Trust Settings](https://support.apple.com/en-us/102390). One that a device
  management service installs is trusted at once. The app needs nothing of its own.

Built: Unix signals, through the coordinator, and single-instance activation on Wayland (N8's evidence). M4 builds the
rest, per platform, as a host layer beneath the entrypoint (layer 2), so each app gets them by composing it.
