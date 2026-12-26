# 2026-12-26: a ring wherever a key leads, and the line beneath a PDF (issues 241 and 244)

Small faults that testers met. The first focus itself, which the branch is named for, is on a branch of its own.

## What changed

- **What a key's command sends the focus to shows the ring.** Of the session's regions only an item's stages did. Now a call, all the calls,
  and what isn't sent do too, and so does a dialog's title where a key opened the dialog. By a pointer none does, as in a browser.
- **The contract asks for it:** wherever a key's or a letter's command leads the focus to something in view, that is marked and has a ring. Before, it
  looked at Tab's stops alone. It found the dialogs' titles: 78 previews were refused, 76 of them for Help.
- **The line beneath a PDF's pages is never cut as they open.** In a low window the pages took their least height, and with the item's head over
  them the line went over the window's edge: at 390 wide and regular text, from 340 to 380 points high in the tests' window. Whether it stands
  over the pages is decided with the head counted now, and the pages have all of the view there.
- **The window that the issue names wasn't seen cut.** Preview `pdf` at 390 by 480 is the same to the byte before and after, and its line whole in both
  (`line-480-before`, `line-480-after`; so at 844). It was found at ed0ae73c, before the zoom changed that line. A higher head would bring the same
  cut there, and is covered now, but that is reasoning.

## Text drawn bolder: shown by a run, and not mended

Preview `huge` at 390, light. The header's strip is darker by 5% in the first still picture, three launches of three (`bold-1` to `bold-3`), and right
again within one to four seconds, with no input in between; one picture a second later was still dark, another wasn't. So it isn't "until the next input".

- **Ruled out:** that no second frame is asked for. egui asks for one itself as its theme changes. A test of a repaint asked for there passed with
  that repaint taken out, and it was reverted.
- **What fits all of it,** though no run timed the second frame: the first pass is blended for a dark ground, egui's own start, and the second lays all 26,000
  lines out again for the light one. Until that is done the first one shows.
- **egui's own remedy isn't open to us:** `request_discard` shows a pass only once it is right, but `native-egui` allows one pass a frame, since a
  frame does what was asked for.
- **What is left:** the program says its ground before the first pass, which adds something to `App`. Done since ([m3-ground](2026-12-26-m3-ground.md)).

## Evidence

- Tests: `joining::what_leads_to_the_next_call_leads_to_its_top` and `decisions::enter_in_a_note_begins_a_line_and_sends_nothing` for the regions,
  `focus::a_dialog_opens_on_its_first_control_and_gives_the_focus_back_to_what_had_it` for the title, `pdf::the_line_beneath_the_pages_is_never_cut_as_they_open`
  (300 to 900 points, two widths, two sizes of text) and `pdf::in_a_low_window_the_pages_have_all_of_it_once_a_person_has_scrolled_to_them`.
- Four faults planted, each seen: the ring on the stages alone, none on the title, the head not counted, the pages at their least height. The last went unseen at first,
  so the test takes a window of 390 by 380 as well.
- The contract's check of a ring saw the title without one. For its letters, a fault had a letter's key count as no keyboard: `contract::page::a_phone` and
  `a_picture` in `mikoshi-preview` refused the ring that `t` lacked.
- A window dragged from 560 points high to 340 and back, and from 340 to 560 and back, leaves the place in the page that is read, to the point
  (`pdf::a_window_that_is_dragged_low_and_high_again_leaves_the_place_in_the_page_that_is_read`). The page's number may be the next one's meanwhile, for
  a higher window shows more of that. Its fault: the list slips by 30 points as its height changes.
- Captures in `.state/shots/preview/`: `title-ring` (390) and `title-ring-wide` (1280), light and dark, for how the ring on a title looks; `line-*`; `bold-*`.
