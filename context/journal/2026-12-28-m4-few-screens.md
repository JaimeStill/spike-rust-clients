# The page's rules on fifteen states, on egui (M4, 0019)

The contract's walk of a whole page, `contract::page`, ran on 137 states on the headless backend in every pull request, and on egui only after a
merge. It took half of all test time, and what ships is egui: a key that egui's test driver had no name for failed 111 of its 137 states there
all day, while each pull request passed.

**Now** a pull request walks fifteen states, on egui. The other 122 are walked there among the stress tests, and the headless backend walks none; its
own contract is proved by `native-components`.

**Egui costs less than twice as much.** `calls_that_wait` took 32 s on egui and 17.8 on headless, and `calls_that_are_chosen_on` 26 and 13.6, in the suite's
own build on the development laptop, one at a time.

**The choice.** The walk's rules are about kinds of control, keys and widths. Counted over the 137 states, there are eleven kinds. The fifteen hold each
kind, each two kinds that any state has at once, and each kind at each width that it has, but for a slider on a phone. The next piece makes the walk take only what a state adds, and then all of them come back.

**What it takes.** The preview's suite on the build machine is 726 tests in 40 s, the slowest of the fifteen 25 s (f1c20982). On Windows, the 137 took 1,830 of
3,518 test-seconds in 351's job.

**What may slip by until the night:** a fault of the page's rules that only one of the 122 has. Which planted faults the fifteen see goes with the next piece's
record.
