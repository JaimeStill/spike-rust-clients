# Context

**The experiment ended on 2026-12-29.** Jaime closed it before its last milestones: the questions it was made for are answered, and what was
left would have polished one app. Nothing more is built here. The repository stays as the worked example behind the Standards Lab's draft for
Rust, and is archived once the web client has what it needs from it.

## What it answered

**What foundation does a native client need?** One like Web Elemental's: layers that depend downward and parts that are cheap to replace. The
platform is 23 crates in `native/`, in nine [layers](../docs/layers.md) that a check enforces, and Mikoshi's desktop client stands on
them in `mikoshi/`. 93 of the web client's 94 features [pass](parity.md) and one differs by choice. Jaime tried the last build on the day it ended
and had only small things to say.

**Which rules should Rust code follow?** They are in [`STANDARDS.md`](../STANDARDS.md), each with how it is held and how far it is proven.
The Standards Lab takes those that held.

**How far can agents take a project like this?** Agents wrote all of the code and reviewed each other's. Jaime set the goal, chose between
designs and tried the builds. The most important fault, that similar things worked differently from one screen to the next, was found by Jaime in
use, and by none of the agents' reviews. That is why designs are drawn first now ([leading](leading.md)).

## What it didn't prove

- That a second app can stand on the `native-*` crates. Only Mikoshi's client does.
- Phones. The crates build for Android and iOS, and typing on Android's own keyboard never worked in a test (issue 57).
- Installers and signed packages. None was made.
- Windows and macOS in daily use. Nobody has worked with the app there. A pull request builds it there and tests the crates that meet the system;
  the tests of the app's screens run there only in a whole run, which has to be started by hand now.
- Use by anyone but Jaime.
- Video outside Linux, and sound in AAC outside Linux: there the client offers a download.
- The app's screens are tested on a drawing backend of our own, and the app ships with another, egui, which has tests of its own.
- What it cost. [Costs](costs.md) has the tokens, and lists the times a person stepped in only up to M3.

**Before building on the crates, read the open [issues](https://github.com/JaimeStill/spike-rust-clients/issues).** All are labelled `known-limit`:
what someone has to know about safety, accessibility, languages and single platforms. The rest were closed on 2026-12-29, most of them
as not planned, so a closed issue isn't always mended.

## What was left unfinished

These branches are on GitHub, and none is in `main`.

| Branch | What it is | Where it stands |
|---|---|---|
| `m4-sound-wave` | A sound shows its wave as it plays (D28) | Pull request 430, closed. Accepted at f670431e. The client wasn't built with the five changes after that |
| `m4-files-bar` | A file's page has one scroll bar in a low window; why a file failed is easier to find (D20, D33) | Tests passed at 23d44266. Never reviewed |
| `m4-reading-2` | A chat stays in place while someone reads (issue 407) | One random test fails, seed 64: a waiting approval moves by 4 points |
| `m4-split-beside` | The layout `split` | Never compiled |
| `m4-mail-state` | What the layout `mail` needs beneath its screens | Accepted at 019bb118. No screen uses it |
| `m4-said-state` | Search in what was said in the chats | Accepted at 9ae3ff45; one change after that wasn't reviewed. No screen uses it |

Of [the milestones](milestones.md), the rest of M4, and M5 to M7, weren't done: the chat's new look, moving by direction, notices, the
notes app, the comparison with a web view, devices and releases.

## Where the results go, and what is next

The lead opens each pull request from a clone under `.agent/repos/`, and Jaime merges it. Nothing is written to those repositories in another way.
**The closing is done** when each row below has landed and Jaime has said yes to archiving this repository.

| Result | Where it lands | Merge order |
|---|---|---|
| A page on testing | [architecture 66](https://github.com/standards-lab/architecture/pull/66) | first |
| A draft standard for Rust | [architecture 67](https://github.com/standards-lab/architecture/pull/67) | after 66 |
| Principles for interfaces | [architecture 68](https://github.com/standards-lab/architecture/pull/68) | after 67 |
| The experiment's answer, and what could follow, in the lab's roadmap | [org 295](https://github.com/standards-lab/org/pull/295) | after 68 |
| This way of working, and drawings before building | Marathon: [claude-plugins 113](https://github.com/standards-lab/claude-plugins/pull/113), then [114](https://github.com/standards-lab/claude-plugins/pull/114) | on its own, then a release |
| The service's changes | [capstone-mikoshi 46](https://github.com/JaimeStill/capstone-mikoshi/pull/46) | on its own |
| The web client beside the native one ([improvements](mikoshi.md)) | A goal in the lab's roadmap, the first that the new Marathon runs | after 46 and Marathon |
| What leadership reads: an overview, and a page for each layer | Private pages, written with Jaime | last |

**Next here:** the whole of CI is run once on `main` by hand, that commit gets a tag, and the lab's links move to it.

What must not be lost until then is this repository's history with the six branches above, and the pages of [reports](reports.md).

**What could follow:** [horizons](horizons.md), [the drone's ground station](follow-on-drone.md), [compute for
tasks](follow-on-compute.md) and [machine states](follow-on-machine-states.md).

The other pages in this folder say what was so while the work went on. The captures that they name by a path were kept on one laptop,
and were deleted when the experiment ended. The tests that they name are here.

## Read next

[Leading](leading.md), [parity](parity.md), [questions](questions.md), [journal](journal/), [reports](reports.md), [costs](costs.md),
[factory](factory.md), [from Blood](from-blood.md), and in `docs/` the [decisions](../docs/decisions/), [layers](../docs/layers.md),
[tokens](../docs/tokens.md), and [hosts](../docs/hosts.md).
