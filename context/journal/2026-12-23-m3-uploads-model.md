# 2026-12-23: the uploads' own module

**The uploads are a closed module of the state, as the settings are** (m3-uploads-model, issue 123, C18c and C14).
`uploads::Model` owns the uploads, their notes on disk, the next number and what was told, which were four fields of
`State` that any of its files could write. It is handed the turns and whether the client only reads, and each operation
returns what the state is to do: tell, take a notice away, set one, or read the view again.

- It changes nothing a person meets. Before the move, 300 walks of 250 steps each were recorded (files added, paused,
  gone on with, cancelled, cleared, failed, answers that came late, notes that failed, 1,052 restarts with what was on
  disk), and what the state told, showed, listened to and waited for at each step is the same after it.
- An upload that goes marks its own note. Before, that was right only since each caller had marked it first.
- `Turns` counts what the state asks, so that a module can be handed the count without the whole state.
- Such a walk with restarts is a test now (`unfinished.rs`), with rules in place of the record: a client finds every
  note there is and goes on from there, and the disk holds what isn't over. No walk went over a restart before.
