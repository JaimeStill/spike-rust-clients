# Proposal: a testing strategy for the Elemental Architecture

This is a proposal to [`standards-lab/architecture`](https://github.com/standards-lab/architecture), which is read-only from here. On 2026-12-28 Jaime
asked for tests that are "fast, efficient, and cover all of our critical bases", and for a page that the Standards Lab can use. This repository is trying
the strategy as C10 of its [standards](../../STANDARDS.md), by [decision 0019](../decisions/0019-economical-tests.md). Jaime decides whether it is offered to the
lab, and when.

It is written for any project, whatever its language or size. Where a test's file stands and what it is called belong to a language's own standard. The
lab's Go standard covers that in [tests and documentation](https://github.com/standards-lab/architecture/blob/main/standards/go-elemental/principles/tests-and-docs.md).

## The strategy

A test costs time on every run, so it should be kept only while the faults it would catch are worth more than that. In most projects nobody checks this.
Tests are added one at a time, each for a good reason, and after a while many of them prove the same few things. This page is about looking at the suite as a
whole, and the sections below say how.

### 1. Write down what must never fail

Keep a short list of the failures that would cost a person something they can't get back. Lost work is one. Others are a message sent twice, an
action approved that nobody approved, and a secret shown on a screen. Beside each, name the tests that guard it, and say what no test guards yet.

What is on the list is tested in depth, and always before a merge. Everything else can be tested less, or later. Keep the list short enough
that it still tells people what matters most. Ours has ten entries.

### 2. Test a behaviour once, where it is decided

If a rule belongs to a button, test it on the button. There is no need to test it again on every screen that has one. A good way to find this kind of repetition is to
look at what happens when something breaks: if one fault makes a hundred tests fail with the same message, ninety-nine of them can probably go.

### 3. Test what people will run

Use a stand-in only where the real thing is slow, expensive or not yours, and compare it with the real thing on a written schedule, because every test that uses the
stand-in depends on the two behaving alike. If there is a second implementation that nobody uses, one small program is enough to show that it still works.

### 4. Choose when each test runs

| When | What runs | Why |
|---|---|---|
| While working | What the change touches, on one system, in about a minute | The author still remembers what they changed |
| Before a merge | What the change can affect, found from the dependencies, and everything on the critical list. Other systems only where the code deals with them | This decides whether the change goes in |
| Each night | Everything, on every system, with the load, endurance and speed tests | These find rare problems, and once a day is often enough |
| Before a release | Whatever needs a person's own machine or the real service | This decides whether people get it |

Try not to run the same thing twice. The author doesn't need to run the whole suite when the server is about to do it, and nothing has to run again after a
merge if it has just passed before it.

Name someone who reads the nightly result every morning. If it failed, fixing it comes first. If it didn't run at all, that has to be as visible as a failure.

### 5. Make tests give the same answer every time

- Don't let a test wait for real time to pass. Give it a clock that it controls. When it has to wait for something real, check repeatedly up to a limit, and fail when
  the limit is reached.
- Give each test a folder of its own, and don't let it read another test's files.
- Where events can come in any order, generate the orders at random, and have the tool reduce a failing one to the shortest that still fails. Keep that
  one as a test with a name.
- When a test fails only now and then, fix it or remove it within a week. Running it again is fine for finding out why, but not for getting a pass. Once people expect
  false alarms, they stop reading the failures.

### 6. Make each new test fail once

A new test can pass whatever the code does, and nobody will notice. So break the code on purpose, check that the test catches it, and put the code back. Several of these
can share one build, which keeps it cheap.

### 7. Find out why the suite is slow before working around it

Start by measuring which tests take the time, and ask what each of them proves. It is tempting to add a cache, a queue, a second machine or a tool that picks which tests to
run. Any of those may be worth having, but each needs looking after, and each makes the original problem harder to see.

### 8. When a test is removed

Move it to the nightly run first, unless another test clearly covers the same thing. Don't remove one only because the coverage report says that its lines are covered elsewhere. That
report shows which lines ran, and not whether anything checked the result. Write down what the removal gives up. If the nightly run later finds a fault that turns out to belong on the critical
list, its test goes back to running before the merge.

**Smaller projects** with a few hundred quick tests need only sections 1, 2 and 5. We don't recommend a ratio of small tests to large ones, because we found no evidence for any.

## What happened when we tried it

This repository is a desktop client with about 2,900 tests, which run on Linux, macOS and Windows. We made the changes on 2026-12-28.

| | Before | After |
|---|---|---|
| Test jobs for a pull request that touches seven parts of the app, on Linux, macOS and Windows | 23, 20 and 39 minutes | 14, 9 and 12 minutes |
| Time from the start until the last of them is done | 39 minutes | 15 minutes |
| Tests in those jobs, on Linux and on each of the other two | 2,989 and 2,961 | 2,193 and 1,257 |
| Machine time for everything that such a pull request starts | 116 minutes | 38 minutes |
| Machine time for a full run | 119 to 170 minutes, after every merge | 124 to 132 minutes, once a night |
| Faults that a night found after a pull request had let them through | not known | one on the first day, in a test and not in the app; the project ended that day |

The first four rows compare one pull request with a second one that was made to start the same checks a day later. Each ran once, on rented machines that vary in speed, so
small differences mean nothing. Some of the full runs before the change ended in a failure, which may have made them shorter. The runs are listed in the [journal](../../context/journal/2026-12-29-m4-testing-page.md).

- **On Windows and macOS, most of the saving comes from running less before a merge.** The tests of the app's screens then ran there only at night, and that is about 95% of the test time
  saved on Windows and all of it on macOS, counted over all threads. Of the time saved on building, at least a quarter to two fifths comes from cheaper builds. On Linux everything still runs before a merge except the tests of a
  second way of drawing and some repeated ones. If a test that waits for the night finds a fault, we hear about it up to a day later. The project ended before we could count how often that happens.
- **A full run costs about as much as it did.** We save by running it once a day and not after every merge.
- **Half of the test time went to one check.** It tries every control on a screen, and it ran on 137 states of the app's screens, although most of what it proved was the same on all of them. The tests
  that guard most of what a person could lose took about 5% of the time.
- **We had worked around the slow suite before asking why it was slow.** Within about a week we had built a queue for heavy jobs, set up a second machine and written a planner that picks which tests to
  run. All three are useful, but we could have measured the tests first.
- **One of our cuts made another step slower.** When pull requests stopped building some of the tests, a later step started building them for itself, and went from about five seconds to
  about five minutes. It took us an evening to notice, because we were only looking at the step we had changed.
- **The full run after each merge failed for hours one day while merges went on.** Reading it wasn't anyone's job.
- **Writing the critical list turned up gaps.** For example, deleting was protected against a mistaken press for one kind of thing and not for two others, and nothing but a manual check compared our stand-in for the
  service with the real one.
- **We considered dropping the rule that each new test has to fail once.** We found no study of it. We kept it because our own records show it exposing weak tests several times, and
  once 94 tests that still passed when no text was drawn at all.

## What other people have found

- In four kinds of software, from medical devices to a web browser, 70 to 97% of the faults needed only one or two particular conditions to appear. In a fifth, the parts of a spacecraft's software ranged from 47 to
  97%. So testing pairs is a good place to start, though it won't find everything ([Kuhn, Wallace and Gallo, 2004](https://csrc.nist.rip/groups/SNS/acts/documents/TSE-0172-1003-1.pdf), table 1).
- Test suites that were reduced using coverage missed as many as 52% of the builds that had really failed ([Shi and others, 2018](https://mir.cs.illinois.edu/gyori/pubs/issta18.pdf)).
- Of 161 fixes to unreliable tests, 45% were for tests that didn't wait properly for something to finish. In the same study, 78% of the unreliable tests had been unreliable since they were written
  ([Luo and others, 2014](https://huang.isis.vanderbilt.edu/cs8395/paper/flakytest.pdf)).
- Google sorts tests into sizes by how they run, what they are allowed to do and how many resources they use ([Software Engineering at Google, chapter 11](https://abseil.io/resources/swe-book/html/ch11.html)).
- The Rust compiler's project runs a small set of tests, on Linux, for each push to a pull request. Before a change is merged, a larger run covers many systems, though most of those only build
  ([its guide](https://rustc-dev-guide.rust-lang.org/tests/ci.html)).

All of this comes from one project. Trying the strategy in one of the lab's Go services would show which parts apply more widely.
