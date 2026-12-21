# 0006: A thin client, composed at one root, of closed systems

Settled on 2026-12-20 by the lead session, from Jaime's direction the same day. Its rules are tried in the app shell,
M3's second concept, and judged in M5's review.

## A thin client of the web services

The native platform is a window onto the web services; the server is the system. So the client runs no daemon, no
message bus, and no IPC, except that a second launch hands over to the running app, so that two copies never write one
settings file. Uploads that outlive the window resume from the server at the next start. A server is reachable in most cases, forward too,
where a nearby service or relay answers when the link home doesn't; so the client speaks open standards, takes the
service's address from configuration, and never assumes which service it is ([horizons](../horizons.md)). Its lowest
layers stay flexible: that is where innovation across the organization stands. Deeper native systems work,
such as sensor streams feeding the server, is out of scope and kept in [horizons](../horizons.md).

## One composition root, run by a lifecycle coordinator

After the architecture's [composition root](https://github.com/standards-lab/architecture): each platform's
entrypoint (the desktop `main`, the Android activity, the iOS app) owns the process, its event loop, and its folders,
and hands them to the root. The root declares every piece and what it depends on: folders, the disk, the secret store,
the settings, the catalog, the themes, the network client, the runtime, the state, the backend, and the Reactors. Nothing
beneath it constructs a dependency. A lifecycle coordinator starts the pieces in layers and shuts them down in reverse,
so that settings are written, streams cancelled, and uploads' notes kept when the app closes or a phone suspends it.

- A wiring mistake fails loudly at start-up; content that is wrong (a damaged set, damaged settings) is input, and
  becomes a notice with a fallback.
- Preferences change while the app runs: the settings are a node, and what derives from them derives again in state, not
  by running the root again.
- There is no Reactor for writing settings: State writes behind each choice, one write at a time, and the `state`
  subsystem's shutdown waits for the last (the builder's proposal, accepted). The single copy is claimed by a lock held
  for the process's life, on every platform; the socket only carries the handover.
- The coordinator incubates in `mikoshi-app` and graduates to layer 2 ([layers](../layers.md)).

## Each closed system speaks in Queries, Commands, Events, and Reactors

Jaime's expansion of the architecture's operation types: every process, service, crate, or module keeps its procedures
and types inside, and its interface is made of:

- **Queries**, which read: no side effect, the same answer for the same state.
- **Commands**, which change: atomic, idempotent where they can be, each saying whether sending it twice is safe (N7).
- **Events**, which tell of a change made or a condition met: emitted, never asked for, and never a command.
- **Reactors**, entry points woken by an occurrence rather than a caller (a subscription, an interval, a change on disk,
  a wake on demand), declared in the root and run by the coordinator. A Reactor changes state only by sending Commands
  through the same runner as keys and clicks.

The interface is plain data and names no transport, so that what runs in one process today could be carried between
processes later. Candidate C15 in [STANDARDS.md](../../STANDARDS.md) holds it.

## What it already changes

`Themes::theme` answers the theme and, once, the notice text: an Event inside a Query, so calling it twice gives two
answers. In the shell the theme is a Query, re-reading sets is a Command sent by the catalog's watcher, and "what is
wrong with the look" is an Event.
