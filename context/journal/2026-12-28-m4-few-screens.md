# The page's rules on twenty states, on egui (M4, 0019)

The contract's walk of a whole page, `contract::page`, ran on 137 states on the headless backend in every pull request, and on egui only after a
merge. It took half of all test time, and what ships is egui: a key that egui's test driver had no name for failed 111 of its 137 states there
all day, while each pull request passed.

**Now** a pull request walks twenty states, on egui. The other 117 are walked there among the stress tests, and the headless backend walks none; its
own contract is proved by `native-components`. On egui all 137 were green before this, with the key mended (360): the stress run on 367ece28 passed 158 of 158 in
1003 s. The rule for the keys of a Mac (e9ac31e7) came with 355, and ten states of places. Main's run 52400089712
on 93824a48, with both, walked all 147 green: 168 of 168 in 1,564 s.

**Egui costs less than twice as much.** `calls_that_wait` took 32 s on egui and 17.8 on headless, and `calls_that_are_chosen_on` 26 and 13.6, in the suite's
own build on the development laptop, one at a time.

**The choice.** The walk's rules are about kinds of control, keys and widths. Counted over the 137 states, there are eleven kinds. The first fifteen hold each
kind, each two kinds that any state has at once, and each kind at each width that it has, but for a slider on a phone. The review (a392fe) found
what a count of kinds leaves out, and five more came for it: the notices, a layer of their own; the settings, the only choice with keys of its own; a context to
rename, a field whose Enter sends; one to move, a tree in a dialog; and one to delete, the button that can't be taken back. The next piece makes the walk take only what a state adds, and then all of them come back.

**What it takes.** With fifteen, the preview's suite on the build machine was 726 tests in 40 s, the slowest of them 25 s (f1c20982). On Windows, the 137 took 1,830 of
3,518 test-seconds in 351's job.

**What may slip by until the night:** a fault of the page's rules that only one of the 117 has; `docs/critical-bases.md` says so in row 10. Which planted
faults the few see goes with the next piece's record.
