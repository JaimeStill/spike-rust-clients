# Horizons

Concepts this effort turns up that are **out of its scope**, but worth a follow-on effort of their own (Jaime,
2026-12-20). Each says where it came from, what it would build on, and what would start it. The lead adds to this page
whenever the work shows an opening for something new, and each milestone's report lists what was added. Nothing here is
built in this effort; what this effort builds keeps each one possible.

## The scope this effort keeps

The native platform is a thin client of the web services: the server is the system, and the app is a window onto it.
So it uses no daemons, no message bus, and no IPC beyond one thing: a second launch hands over to the running app, so
two copies never write one settings file. Uploads that outlive the window are resumed from the server at the next start.

## Concepts for a follow-on

| Concept | What it is | Builds on | What would start it |
|---|---|---|---|
| **Native systems infrastructure** | Programs without a window that run on a device and feed the web services: sensor streams as a data source, a device's files or logs. | Layers 1 to 4 of [layers](layers.md), the network SDK, the lifecycle coordinator, and a Reactor woken by the device; an app of its own composition root, with no UI layers. | A data source the server can't reach itself. |
| **Background work across processes** | A daemon, or the platform's own mechanism, for work that outlives the app: systemd user services, launchd agents, Windows services, Android foreground services and WorkManager, iOS background transfers. | The closed systems' Queries, Commands, and Events, kept free of transport, carried over a local socket or named pipe by a protocol of our own, not D-Bus or XPC. | A native program that must keep running when no window is open. |
| **The crate factory as a product** | The graduated crates, versioned and documented on their own, as the base every native program starts from. | [Layers](layers.md)' graduation criteria; M5's review and M6's standard. | A second native program. |
| **Tokens across clients** | One token schema and resolver for the native and web clients, the web applying it to CSS variables at runtime. | `native-tokens`, compiled to WebAssembly and checked by `mise run check`. | The web client's next design work ([tokens](tokens.md) §6). |
