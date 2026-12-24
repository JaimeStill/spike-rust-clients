# Proposal: two principles for the Elemental Architecture

A proposal to [`standards-lab/architecture`](https://github.com/standards-lab/architecture), which is read-only here.
Jaime named both on 2026-12-24. This repository tries them as C21 and C22 of its [standards](../../STANDARDS.md), and
their evidence is [kept there](../evidence.md#c21). They go up once the code has proven them, and with what it taught.

## The core decides, and its driver does the work

Every element of the architecture is one of two things to its neighbor. A **core** holds the rules of a domain. It is
given facts and gives back what is to be done. A **driver** meets the world: it brings the facts, does the work, and
brings back what came of it.

The core performs no I/O, reads no clock and starts no loop. Time, input and the answers of others are handed to it. The
driver names nothing of the core's inside: it passes on what it was given without judging it. Each can then be replaced,
tested and read without the other.

It is why the layers are cut where they are:

- A **domain service** decides what an operation means, and a transport calls it.
- A **composition root** declares what an application is made of, and the coordinator runs it.
- A **window's interaction** decides what a key or a press means, and the frame draws, tells and runs what comes of it.
- A **device's control** decides what follows a reading, and its loop reads the sensor and moves the motor.

Two questions show whether a line is drawn right. Can the core be tested with values alone? Can the driver be read
without learning the domain's words?

It belongs beside [dependencies flow downward
only](https://github.com/standards-lab/architecture/blob/main/principles/downward-dependencies.md): that says which way
knowledge goes, and this says what each side may know.

**Where it stops.** What only passes data on has no rules to hold, and needs no core. A driver's own rules, such as when
to try again, are a domain too, and may have a core of their own.

## An order that matters can't be got wrong

Where steps must come in an order, the interface makes the wrong order impossible, or has no steps. It doesn't document
the order and trust its caller. An order that only the caller knows is an inside that has leaked, however private the
fields are.

By preference:

1. **No order.** What was kept in step is derived when it is asked for. An open list isn't closed when the focus leaves:
   it is open only while the focus's stay goes on.
2. **One operation.** The element does the steps itself, in one call, and they are private.
3. **An order in the types.** Each step uses up the one before and gives the next, so that the wrong order doesn't
   compile.
4. **A loud failure.** Where the language can't say it, the wrong order fails at once and says why, as a composition
   root's wiring does at startup. It never gives a wrong answer in silence.

A language's standard says how. Rust moves a value, so that a step taken can't be taken again. Go has no such move, so
there the second form comes before the third: one function that owns the order, or a constructor that returns only what
is ready for use.

**Where it stops.** Steps that may come in any order get none. A state known only as the program runs is a value that is
asked, not a type.

## What the first use showed

A window's frame in this repository, 2026-12-24 ([journal](../../context/journal/2026-12-24-m3-frame.md)).

- **The order went into the types, and the code can be read.** A round of a frame passes from step to step by value. Of
  eleven orders that callers had kept, three are gone (one leaves a remainder: the open list's places are still emptied,
  in `show`), four are in the types, and four stand in one place with their reason.
- **What needs no clearing can't be cleared too late.** A note of the last event was kept from one frame to the next,
  and a review found that a key could press what nobody had seen. The mend proposed was to clear it at the right moment.
  The one made has the note go with the step that needs it, by value, so that there is nothing to clear.
- **What no type can hold is the driver's part:** a page that is out of date, a command that it was given and didn't
  run.
- **The core still does some output:** it tells an accessibility tool and asks for another frame itself. Giving both
  back as values is next (0015, step 5); its size isn't measured.
- **One exception stands.** To paint needs the measures of a text at once, so what shows a page is handed the surface.
  It is to be a part of its own, over the core; today the core's step `show` still builds it, and that cut is untried.

It is one use in one program. Two more are wanted before this goes up: another domain here, and one in Go, which is
outside this repository and Jaime's to choose.
