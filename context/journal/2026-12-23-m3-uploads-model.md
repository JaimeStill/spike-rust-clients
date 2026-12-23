# 2026-12-23: the uploads' own module

**The uploads are a closed module of the state, as the settings are** (m3-uploads-model, issue 123, C18c and C14).
`uploads::Model` owns the uploads, their notes on disk, the next number and what was told, which were four fields of
`State` that any of its files could write. It is handed the turns and whether the client only reads, and each operation
returns what the state is to do: tell, take a notice away, set one, or read the view again.

- It changes nothing a person meets. Before the move, 300 walks of 250 steps each were recorded (files added, paused,
  gone on with, cancelled, cleared, failed, answers that came late, notes that failed, 1,052 restarts with what was on
  disk), and what the state told, showed, listened to and waited for at each step is the same after it. The recorder
  isn't kept. It was a test of its own that ran the walks from fixed seeds and wrote a line for each step: what was
  done, what was told, and a hash of all that shows, is listened to and is waited for. It was run on main at `3d8b930`
  and on this branch at `89eec9a`, and both records have the SHA-256 that begins with `df50816013cb4c9a`.
- An upload that goes marks its own note. Before, that was right only since each caller had marked it first.
- `Turns` counts what the state asks, so that a module can be handed the count without the whole state.
- Such a walk with restarts is a test now (`unfinished.rs`), with rules in place of the record: a client finds every
  note there is and goes on from there, and the disk holds what isn't over. No walk went over a restart before. It has
  no note that failed and no client that only reads, which the 300 had.
