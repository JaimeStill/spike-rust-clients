# Questions for Jaime

Each has the default the work proceeds on. An answer moves to a decision record.

| # | Question | Default | Asked |
|---|----------|---------|-------|
| A2 | Will any client need Arabic, Hebrew, or other right-to-left text? egui can't lay it out | No | 2026-12-19 |
| A3 | Is there an Android phone to try a test app on, for typing, scrolling, and selecting? | No: the emulator only, and the record says so | 2026-12-19 |
| A4 | Where is the gateway key kept between runs? | The system's own store for secrets, one entry for each gateway address: the Secret Service on Linux, Keychain on macOS and iOS, Credential Manager on Windows, and a key of the Android Keystore that encrypts a file there. Where there is none, such as a Linux session without a Secret Service, the person types it at each start, and no file holds it. Nothing stores a key yet | 2026-12-20 |
| A5 | Are the looser speed limits in [0002](decisions/0002-foundation.md) acceptable? The first one, 4 ms a frame, was missed by a few frames in ten thousand with an accessibility tool attached. They were set after that miss | Yes: 4 ms with no tool; with one, 99 of 100 frames within 4 ms and none over 8, on the fast and the efficiency cores | 2026-12-20 |

## Answered

- **A1, a Mac over SSH** (2026-12-19): there is none. macOS and iOS run on GitHub's runners only. Jaime
  may buy a Mac mini. Nothing waits for one. Record each thing the runners can't settle, so that the
  purchase can be judged by what it would add.
