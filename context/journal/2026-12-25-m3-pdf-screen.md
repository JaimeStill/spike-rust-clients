# 2026-12-25: a PDF shows in the item's view (I4)

**The pages of a PDF show under each other, as wide as the pane up to 125 % of their size on paper, drawn by `native-pdf` for the
display's own pixels.** Beneath them a line stays in view: "Page 3 of 41", and Download. How they show is in [0016](../../docs/decisions/0016-pdf.md); the choices that are
Jaime's to change are A25 to A27 in [questions](../questions.md).

**Probe.** 16 pages of 7 of the demo's files, as the crate draws them, beside poppler's drawing, by eye: the same but for one. Where
`sailing-the-sea-of-osint.pdf` names a font that it doesn't bring, the crate takes one with serifs and poppler one without. `portfolio.pdf`
is an Adobe portfolio, whose one page says to open it in Acrobat.

**Two gaps beneath the screen, built by the lead's word:**

- **`Backend::scale()` and `Ui::scale()`.** What draws a picture elsewhere has to know how many pixels a point is. Another display
  counts as another width.
- **`Leaves`, in `native-components`,** which names no PDF. A `Body` lays all of itself out in each frame and stays by its distance from the
  top; ten thousand pages need rows, and another width has to leave a person as far down the same page. It is a `List` with the shapes
  known beforehand, and what grows over the pages is held by `Pieces`, which is what holds a `Transcript`. `Pieces` wasn't widened. Its
  page says which of the three to take. It closes no part of issue 230, whose rows lay out their own words.

**The line beneath the pages** is there since what stands over an item scrolls away, and with it Download, for up to ten thousand pages. In a
low window, or with the largest text, it goes to the end of the item and all scrolls as one, so that six lines of the page are always seen. A PDF that
shows no page has Download where every other item has it, so there is one on the screen.

**Which page is read** is told by a line through the view: its middle, and near either end of the document it moves to the view's own
edge, so that the first and the last page are each read somewhere. Read at the top, a last page that is shorter than the view would never be.

**Found, by what found it:**

- By a test at every text size: the words about missing letters pushed the page out of view, which let it go, which took the words
  away, and so on for ever. `Pages` keeps the last page that was seen while none is.
- By a test: a page's note counted against the view that tells which page is read, so the words of one page made it another.
- By the contract, on egui: a page of more than 2,048 pixels was painted nowhere, silently, since the card of the test's window takes no more. A
  picture with no level that the card takes shows its smallest now, sent coarser (`native-surface`, `native-egui`). Any picture could have met this.
- By the contract: `SeePages` had no meaning of its own.
- By eye: Download stood too close to the rule over it; the ring around the pages lay on white paper, where that of the dark theme hardly
  shows, and stands beside it now; and a locked PDF said "This content type can't be shown", which is untrue of its type. Where there is a
  reason it is "This file can't be shown." and the reason, for pictures and texts as well.
- By the compiler, on merging: an error's own words, which a person isn't to read, went into a page's. `native-pdf`'s `Failed` keeps them, and shows "The
  program that draws it failed."
- By the planted faults: the test of what grows over the pages saw nothing of `Pieces`, for the list holds a page that is in view by itself. It
  has a case now that only `Pieces` holds. And a test that waited for rest had no end.
- In use, on the real files: nothing that the tests hadn't. What the compiler stopped wasn't counted one by one: mostly a new `Source`,
  `Command` and `Id` that some `match` had no answer for, which is what those are exhaustive for.

**What was done by hand that a crate should do:** the screen divides its height for the line beneath the pages itself (`arrange_page_read`,
`screen/pdf.rs`), as the composer's does. The height is an issue to
come; the pages' name, which stood twice, is `Leaves`' own since the review.

**Lines** added, code and then tests: `native-components` 337 and 354 (`Leaves`), the other platform crates 152 and 62, with tests of
their own within; `mikoshi-domain` 235 and 29; `mikoshi-state` 124 and 127; `mikoshi-screens` 374 and 436, of which `screen/pdf.rs` 233; the
app 7 and 37; the preview 197.

**The preview starts no process.** Its pages are made up (`paper.rs`), so that its captures hang on no decoder's speed, and it needs neither `answer()`
nor `Memory`. The app's own test draws a page through the whole way.

**What differs from the web,** which hands the file to the browser's own viewer: no zoom, search, selecting, printing or list of pages, by the
lead's choice; one look, where that viewer's differs by browser; the words of a page aren't told to a tool, which hears so and is offered the file.

**Proposed, not built: the place of the stages.** An item's own read says how its ingest stands, before any event comes, and there are always five
stages. So where that says it is running, or can be retried, their five rows can stand from the first frame, with their names and "being
read". Then only what a stage adds (an attempt, batches, why it failed) moves the pages, by a line, and once a person has
scrolled it moves nothing already.

**Evidence.** `pdf::*` in `mikoshi-screens` (13 tests), `leaves::*` in `native-components` on both backends, `pages::*` in `native-pdf`,
`content::*pdf*` and `content::a_page_that_failed_*` in the domain and the state, `pdf::a_pdf_of_the_services_*` in the app, the preview's contract on
seven states. Each new test failed over a planted fault, 26 in three rounds. Ten thousand pages open, scroll and are resized with no frame over 5.1 ms, in a
release build held to 16.7 (`item::stress::*::ten_thousand_pages_open_and_scroll_in_time`). On the experiment's own Mikoshi, read only, four of the
demo's files, one of 412 pages: `.state/shots/app/pdf-{decision,fm,sailing,scans}/`. The states: `.state/shots/preview/pdf*/`.
Beside main the older screens' frames take as long (`look:frames`: `item` at 1280 416 µs, 427 before; a PDF 441), and nothing on them has
moved in 1,200 windows (`look:places`).

**Mended after the review** (`m3-pdf-mends`), each with a test that failed before or over a planted fault:

- One file's position had two users: a page that was dropped could take a piece of the file from under the next, which then "failed". The file is
  read by position (`program.rs`), which leaves no order to keep.
- `Leaves` told documents apart by their shapes, so another PDF of as many pages of the same sizes opened where the last one stood. It asks
  whose they are: the item's id and what its content sums up to.
- A page was drawn as high as `floor` said and shown as high as `round` did. `Size::high_at` says both.
- `Failed`'s detail reached nobody. `Error::Undrawn` keeps it for a file, and "Why:" tells it. `TooHeavy` claimed the cause; it says now what is known.
- `State::pdf` and `pdf_mut` read the same content in two ways, and the screen in a third. No order of events shows a difference.
- The tests that count processes count those of their own thread, so they hold beside each other in one process.
- The wheel over the line beneath the pages turns them: a list may be lent the wheel over what stands beside it (`List::turn_over`). A press or a finger there
  is not lent, and what scrolls there itself goes first.

**Mended after a tester's visit,** by the lead's word:

- A cut file passed for a whole one. The decoder says nothing of what it mends, so `damage.rs` looks for the signs. The first ones also
  called three kinds of whole file damaged (a long tail, a wrong `startxref`, a wrong `/Count`), as the reviewer saw; it asks now whether something is
  missing. What it finds, misses and calls wrongly is in 0016, measured.
- On a wide window a page was as wide as it: it stops at 125 % of its size on paper, as in `pdf.js`.
- "Drawing…" stood at a page's top alone. It stands at the top of what shows of the page.
- In a low window the wheel stopped at the item's name and left 25 points of the item. Two causes: the line beneath the pages took the room, and stands
  over them there now; and the name was declared outside what scrolls, so the wheel over it, and the page keys at it, turned nothing. That was so of
  every item, a text's too. The name is declared where it stands.

**What stays open:**

- A page is drawn after the one before it. One that takes its ten seconds holds up the next, though none that is drawn.
- **At 390 wide a page of A4 can't be read:** its letters are about 4 points high. Without a zoom, a phone has Download alone.
- A tool is told of no page's text; what it would take is in 0016, "Left out".
