# Hosts

Jaime, 2026-12-20: the Go web services standardize around open web protocols: responses, logging, and lifecycle
endpoints (/healthz, /readyz) follow conventions any host understands. The native platform does the same: it adopts the
standards each host environment expects. Open standards first, where one exists (POSIX signals, XDG and freedesktop
specifications, HTTP, TLS, server-sent events); where none does, the host's own published contract (the Windows session
messages, Apple's and Android's lifecycles), behind one interface of ours. A program built from the platform behaves as a native
citizen of each, by default, from the lower layers, so no app has to remember.

| Concern | Linux | macOS | Windows | Android | iOS |
|---|---|---|---|---|---|
| Asked to stop (the lifecycle's probe) | SIGTERM, SIGINT, SIGHUP at logout | applicationShouldTerminate; sudden termination | WM_QUERYENDSESSION / WM_ENDSESSION; Restart Manager | onPause / onStop; process killed after | sceneDidEnterBackground; background time expires |
| Save state before | on the signal | on terminate | on end-session | onPause (no later guarantee) | on resign active / background |
| Folders | XDG base dirs | ~/Library/Application Support, Caches | %APPDATA%, %LOCALAPPDATA% | app-private storage | app container |
| Logs | journald (stderr under systemd) | unified logging (os_log) | Event Log / ETW | logcat | unified logging |
| One copy | lock file + socket | the system keeps one; reopen event | named mutex / lock file | the system keeps one task | the system keeps one |
| Scheme, text size, motion | portal settings | NSAppearance, Dynamic Type n/a | registry / UISettings | Configuration | trait collection, Dynamic Type |
| Secrets | Secret Service | Keychain | Credential Manager | Keystore | Keychain |
| Opening links and files | .desktop, xdg-open | Info.plist, open events | registry, activation | intents | URL schemes, universal links |
| Packaging | AppImage / Flatpak / .deb | .app bundle, signed | MSIX | APK / AAB | IPA, signed |

Now (M3 shell): Unix signals through the coordinator. M4: the rest, per platform, as a host layer beneath the entrypoint
(layer 2), so each app gets them by composing it. Candidate rule: N-host, "a program behaves as its host expects, by
default, from the platform's lower layers".
