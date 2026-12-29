# Proposal: a testing strategy for the Elemental Architecture

A proposal to [`standards-lab/architecture`](https://github.com/standards-lab/architecture), which is read-only here. Jaime asked on 2026-12-28 for
tests that are "fast, efficient, and cover all of our critical bases", and for a page that the Standards Lab can use. This repository tries it as C10 of
its [standards](../../STANDARDS.md), by [decision 0019](../decisions/0019-economical-tests.md). It goes up once Jaime has read it. The last
row of its numbers needs two weeks more.

It is written for any project, whatever its language or size. What a language adds, such as where a test's file stands, is its own standard's to say. The
lab's Go standard does so in [tests and documentation](https://github.com/standards-lab/architecture/blob/main/standards/go-elemental/principles/tests-and-docs.md).

## Tests that earn their time

A test is worth what it would find, less what it costs each time it runs. A suite grows by adding, and nobody sees the cost until it is large: each new
test is right by itself, while the whole proves the same few things many times. So a suite is designed, as code is. What it must never miss is written
down first, each behaviour is proved in one place, and each test runs at the moment when its answer is of use.

### 1. Name what must never fail

A project keeps a short list of its critical bases: what a failure would cost a person that can't be given back. Lost work is one, and so are something
sent twice, something approved that nobody approved, and a secret that is shown. For each it says which tests hold it, and what no test holds yet.

The list decides everything after it. What is on it is tested in depth and before every merge. What isn't may be tested lightly, later, or not at all. Ten
entries are enough for an application; a list of fifty says that nobody chose.

### 2. Prove a behaviour once, where it is decided

A rule is proved in the lowest layer that can show it, at the smallest size that shows it. The layer above proves only that it is joined to the one
beneath. A button's rule is proved on a button, not again on each screen that has one.

The sign that this has slipped is one fault that fails a hundred tests with one message. Such tests cost a hundred times what one does, and say no more.

### 3. Test what ships

A test runs what a person will run. A stand-in earns its place where the real thing is slow, costly or not ours, and it is checked against the real thing
on a schedule that is written down, since every test that uses it rests on the two being alike. A second implementation that nobody uses keeps one small
program that proves that the interface holds for it, and no more.

### 4. Run each test when its answer is of use

| When | What runs | Why then |
|---|---|---|
| While working | What the change touches, on one system, in about a minute | The author can still see the cause |
| Before a merge | What the change can reach, by the graph of dependencies; what is critical, always; other systems only where the code meets them | It decides whether the change goes in |
| Each night | Everything, on every system, with load, endurance, real devices and speed | It finds what is rare, once a day and not once a change |
| Before a release | What needs a person's machine or the real service | It decides whether a person gets it |

Each run happens once. An author doesn't run the whole suite to learn what the server will say a few minutes later, and nothing runs again after a merge
that ran before it.

The night has an owner. A red night is the next thing mended, and a night that didn't come is said as loudly as one that failed.

### 5. Leave no test to chance

- **It waits for nothing.** Time is handed to it. A wait for a real thing is a poll with a limit, and reaching the limit is a failure.
- **It shares nothing.** It writes to a folder of its own and reads no other test's.
- **What may come in any order is a property,** drawn at random and shrunk to the smallest case that fails. That case is then kept as a test with a name.
- **One that fails now and then is mended or taken out within a week.** It is run again to learn from it, never until it passes. A suite that is sometimes
  wrong teaches everyone to look away.

### 6. See each test fail once

A test that has never failed may not be able to. The author breaks the code on purpose, watches the new test find it, and puts the code back. Several such
faults go into one build, so that it costs little.

### 7. Look for the cause before building around it

A slow suite is measured before it is worked around. The first question is which tests take the time and what each one proves; a queue, a cache, a second
machine or a clever choice of what to run comes after the answer. Each of those has to be kept working, and hides the cause from whoever comes next.

### 8. Cut with care

A test goes to the night before it is deleted, unless what it proves is named elsewhere. Coverage alone isn't a reason to delete one, since it says that a
line ran and not that anything looked at it. What a cut gives up is written down with it, and if a night then finds a fault of a critical base, its test
goes back before the merge.

**Where it stops.** A project of a few hundred quick tests needs the first section, the second and the fifth, and no schedule. No share of small and large
tests is asked for, since none was found that has evidence behind it: a test is judged by what it touches and what it finds.

## What the first use showed

This repository, a client of about 2,900 tests on three systems, on 2026-12-28.

| | Before | After |
|---|---|---|
| A pull request that changes seven parts of the app: its test jobs on Linux, macOS and Windows | 23, 20 and 39 minutes | 14, 9 and 12 minutes |
| How long its author waits for the slowest of them | 39 minutes | 14 minutes |
| Tests that it runs on Linux, and on each of the other two | 2,989 and 2,961 | 2,193 and 1,257 |
| Machine minutes for everything such a pull request starts | 116 | 38 |
| Machine minutes after each merge | 154 to 170 | none |
| Machine minutes of a night | 132, twice | 127, 124 and 127 |
| Faults that a night found and a pull request had let through | not known | counted from 2026-12-29, for two weeks |

The first four rows are one pull request and a second one made to start the same work on the code of a day later, each run once, with the same parts already built. The machines
are hired and differ, so the minutes are rounded and a small difference says nothing. The numbers and the runs behind them are in the
[journal](../../context/journal/2026-12-29-m4-testing-page.md).

- **Two kinds of saving stand in one number.** Some of it is the same proof for less: cheaper tests, and builds that aren't made twice. The rest is
  proof that moved: on Windows and macOS the screens' own tests, and on Linux those of a second way of drawing, now wait for the night. A pull request
  shows less than it did, and a fault that only those tests find is known a day later. The last row is there to say whether that was right.
- **The night costs what it did.** The cuts were made where a person waits. A night of two hours of machine time, once a day, wasn't worth more work.
- **The cost was one proof, repeated.** A walk that tries every control of a screen ran on each of 137 states, each time over the whole frame of the
  application: 51% of all test time. The tests that hold most of what guards a
  person's work took 5%.
- **A cut moved a cost before it saved one.** Once pull requests no longer built some tests on two systems, a later step built them for itself, and took five
  minutes in place of five seconds. It went unseen for some hours, since everyone looked at the step that had been cut.
- **What was built around it hid it.** A queue for heavy jobs, a second machine and a planner of what to run were made within a week. In that week nobody
  asked why the walk was slow.
- **More runs weren't more safety.** The run after each merge was red for hours and nobody saw it, since nobody was asked to look.
- **Writing the list found gaps that 2,900 tests had not.** Among them were that a deletion was guarded for one kind of thing and not for two others, and that
  the stand-in for the service was compared with the real one by hand alone.
- **A property found in a second what the examples had missed:** a button that drifts slowly never counted as having moved, and so could be pressed too
  early.
- **Seeing each test fail once was doubted and kept.** No study of it was found. The records here showed that it had exposed weak tests again and again, and
  once 94 that passed with nothing drawn.

## What others found

- Two factors together set off 76 to 97% of the faults in four fields, so pairs come before every combination
  ([NIST](https://csrc.nist.rip/groups/SNS/acts/documents/TSE-0172-1003-1.pdf)).
- Suites that were cut by coverage missed up to half of the builds that really failed ([Shi and others, 2018](https://mir.cs.illinois.edu/gyori/pubs/issta18.pdf)).
- Waiting on time is the first cause of tests that fail now and then, at 45%, and 78% of those did so from the day they were written
  ([Luo and others, 2014](https://huang.isis.vanderbilt.edu/cs8395/paper/flakytest.pdf)).
- Google sorts tests by what they may touch and not by what they are called ([Software Engineering at Google, chapter 11
  on](https://abseil.io/resources/swe-book/html/ch11.html)).
- The Rust compiler's project tests a pull request on Linux alone, and every system only as changes go in, several together
  ([its guide](https://rustc-dev-guide.rust-lang.org/tests/ci.html)).

It is one use, in one program. Another, in one of the lab's Go services, would show what of it is ours alone.
