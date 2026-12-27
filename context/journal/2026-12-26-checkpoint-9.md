# 2026-12-26: checkpoint 9, "Finish", is done

**The last of M3's features:** PDF and its zoom, sound, video on Linux, "Open a copy", and what holds across every view. 93 of
94 rows pass, and P7 differs as Jaime accepted. The demo walk passed whole at e78b55e6, by a tester who built none of it (X6 in
[parity](../parity.md)). Jaime heard a video's sound on their own machine, the first real speaker.

**What the day showed:**

- **A rehearsal is worth its hour.** It found six things that no test had looked for, while there was time to mend them. The final
  walk then found one that looks wrong before an audience, a gap beneath a tree's row.
- **Use finds what reading doesn't, and the reverse.** A tester's two clicks 0.31 s apart opened a file twice, where three
  reviews and the tests had a double click at 0.3 s. A reviewer found that a check box would lose its second quick click, which
  no tester had tried.
- **A guard needs its own fact.** "Open a copy" was first kept from opening twice by the button's name and by saying that it
  stops something, which it doesn't. Both held only by chance. `Control::starts` says what is so.
- **A long random walk pays for itself, and has to say its seed.** Main's stress run failed on one seed of 300. It was the
  walk's own rule; but only a test by itself, of the press right after such a key, showed that nobody approves by it.
- **What the lead got wrong:** the dialog for a place to save was put before the walk as if many had no downloads folder. On Linux
  hardly anyone meets it, and a look at the code would have said so.

**What isn't tried** is named in the rows. The most of it needs a person's own desktop, a Mac or a Windows machine.

**To try it:** `mise run build --video --release` builds the client and the program that plays videos, into `target/release/`. The
walk's steps are the demo of Mikoshi's own `docs/client.md`. The pictures went to Jaime by message; those of the walk are in
`.state/shots/x6-final/`.
