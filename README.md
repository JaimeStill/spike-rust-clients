# spike-rust-clients

An experiment in autonomous agent R&D. An AI agent researches, designs, builds and verifies a
native client for [Mikoshi](https://github.com/JaimeStill/capstone-mikoshi), a knowledge service
that has a web client today, in Rust. A person sets the objective and the limits, and reviews the
result.

**It ended on 2026-12-29.** [What it answered, and what it didn't](context/README.md), says where its results went.

It asked two questions:

1. What architecture gives a cross-platform native client the qualities Web Elemental gives a web
   client: layers that depend downward, few dependencies, and parts that are cheap to replace?
2. How far can an agent take a project like this when it starts with principles, resources, and a
   clearly defined objective?

## Where things are

| Path | Holds |
|------|-------|
| [`context/README.md`](context/README.md) | What was answered, what wasn't, and what was left |
| [`context/parity.md`](context/parity.md) | Every feature of the web client, with its status and evidence |
| [`docs/`](docs/) | Settled design: the [decisions](docs/decisions/), with the options rejected, the [layers](docs/layers.md), the [tokens](docs/tokens.md), and the [hosts](docs/hosts.md) |
| [`context/journal/`](context/journal/) | The dated log, a file for each slice, failures included; through pull request 149, one page, [`journal.md`](context/journal.md) |
| [`context/questions.md`](context/questions.md) | Open questions for a person, each with its default |
| [`STANDARDS.md`](STANDARDS.md) | The Rust rules the code follows, and the candidates it tests |
| `native/` | The platform: a Cargo workspace of the crates every native client is built from, each in one [layer](docs/layers.md) |
| `mikoshi/` | The Mikoshi client: a second workspace, on `native/`, which can't see it |
| `templates/crate/` | What a new crate is born from: `mise run crate:new` |

## Working on it

[mise](https://mise.jdx.dev/) provides the toolchain:

```sh
mise trust && mise install
git config core.hooksPath scripts/hooks
mise run check
```

On Linux `native-video-helper` alone needs GStreamer's development files, and its tests the plugins; `native-egui`'s tests need a graphics card, one in software too:
[`scripts/ci/linux.sh`](scripts/ci/linux.sh) names Ubuntu's packages. `mise run build` makes the client, and the
helper beside it where those files are; without them, the client is whole but for video.

Licensed under [Apache-2.0](LICENSE).
