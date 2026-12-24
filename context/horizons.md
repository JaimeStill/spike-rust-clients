# Horizons

Concepts this effort turns up that are **out of its scope**, but worth a follow-on effort of their own (Jaime,
2026-12-20). Each says where it came from, what it would build on, and what would start it. The lead adds to this page
whenever the work shows an opening for something new, and each milestone's report lists what was added. Nothing here is
built in this effort; what this effort builds keeps each one possible.

## The scope this effort keeps

The native platform is a thin client of the web services, as [0006](../docs/decisions/0006-app-shape.md) settles.

## Where it leads

The Elemental Architecture's aim (Jaime's brief, its last slide): libraries interconnect to build systems, systems
interconnect to build organizations, and one organization's data platform federates with others through queries,
commands, and events; owned, not licensed. In it, systems of record at home each own their facts, and platforms and
people forward sense, relay, and act over links that are denied, disrupted, intermittent, or limited, with data stored
and forwarded home. The native platform is that picture's clients and edge programs.

The network is reachable in most cases. Even on links that are denied, disrupted, intermittent, or limited, there are
resources an application can reach, which is why the platform is built on open standards, not on one platform (Jaime,
2026-12-20). The strategy is flexibility at the lowest layers, so that innovation anywhere in the organization can stand
on them. The concepts below are steps toward it, and each says what this effort keeps possible for it.

## Concepts for a follow-on

| Concept | What it is | Builds on | What would start it |
|---|---|---|---|
| **Clients that reach whatever is reachable** | Forward, the link home may be denied or limited, but a network is still there, with services nearby: an edge node, a relay that stores and forwards. A client that speaks open standards reaches whichever answers, and is told which by configuration, not code. | A client built on open standards (HTTP, TLS, server-sent events, plain-data Commands), not one platform's; the service's address as a setting; Commands that say whether they can be sent twice (N7), for relays that resend; C15's interfaces that name no transport. | A deployment where the nearest Mikoshi isn't the one at home. |
| **Native systems infrastructure** | Programs without a window that run on a device and feed the web services: sensor streams as a data source, a device's files or logs. | Layers 1 to 4 of [layers](../docs/layers.md), the network SDK, the lifecycle coordinator, and a Reactor woken by the device; an app of its own composition root, with no UI layers. | A data source the server can't reach itself. |
| **Background work across processes** | A daemon, or the platform's own mechanism, for work that outlives the app: systemd user services, launchd agents, Windows services, Android foreground services and WorkManager, iOS background transfers. | The closed systems' Queries, Commands, and Events, kept free of transport, carried over a local socket or named pipe by a protocol of our own, not D-Bus or XPC. | A native program that must keep running when no window is open. |
| **The crate factory as a product** | The graduated crates, versioned and documented on their own, as the base every native program starts from. | [Layers](../docs/layers.md)' graduation criteria; M5's review and M6's standard. | A second native program. |
| **Modules at every scale** | The same four kinds (C15) at a crate, a program, a system, and between organizations' platforms, so that what is learned at one scale holds at the next. | C15 and [layers](../docs/layers.md); the architecture's federation through queries, commands, and events. | M6's standard, and a second system that federates with Mikoshi. |
| **Code in color** | Syntax highlighting of code blocks in a chat and of files of code and data (Jaime, 2026-12-24: "Sounds great", to it coming soon after M3; the web client has none). | The transcript, which draws its own text: a color alone, never a weight, leaves lines, selection and copying as they are. `syntect`, which runs without C; the licences of its language definitions are to be checked. A few colors from the tokens. | M3's end, by a trial: its speed, what it adds to the app's size, an answer that streams, a file above some size left plain. |
| **Tokens across clients** | One token schema and resolver for the native and web clients, the web applying it to CSS variables at runtime. | `native-tokens`, compiled to WebAssembly and checked by `mise run check`. | The web client's next design work ([tokens](../docs/tokens.md) §6). |
