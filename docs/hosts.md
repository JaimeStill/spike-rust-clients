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
| Opening links and files | .desktop, xdg-open | Info.plist, open events | registry, activation | intents | URL schemes, universal links |
| Packaging | AppImage / Flatpak / .deb | .app bundle, signed | MSIX | APK / AAB | IPA, signed |

Built: Unix signals, through the coordinator, and single-instance activation on Wayland (N8's evidence). M4 builds the
rest, per platform, as a host layer beneath the entrypoint (layer 2), so each app gets them by composing it.
