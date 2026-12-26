# 2026-12-26: a ring wherever a key leads, and the line beneath a PDF (issues 241 and 244)

Small faults that testers met. The first focus itself, which the branch is named for, is on a branch of its own.

## What changed

- **What a key's command sends the focus to shows the ring.** Of the session's regions only an item's stages did. Now a call, all the calls,
  and what isn't sent do too, and so does a dialog's title where a key opened the dialog. By a pointer none does, as in a browser.
- **The contract asks for it:** wherever a key's or a letter's command leads the focus to something in view, that is marked and has a ring. Before, it
  looked at Tab's stops alone. It found the dialogs' titles: 78 previews were refused, 76 of them for Help.
- **The line beneath a PDF's pages is never cut as they open.** At 390 by 480 the pages took their least height, and with the item's head over
  them the line went over the window's edge. Whether it stands over the pages is decided with the head counted now, so it does so in more low
  windows than before. The pages have all of the view there.

## Text drawn bolder: shown by a run, and not mended

Preview `huge` at 390, light. The header's strip is darker by 5% in the first still picture, three launches of three (`bold-1` to `bold-3`), and right
again within one to four seconds, with no input in between; one picture a second later was still dark, another wasn't. So it isn't "until the next input".

- **Ruled out:** that no second frame is asked for. egui asks for one itself as its theme changes. A test of a repaint asked for there passed with
  that repaint taken out, and it was reverted.
- **What fits all of it,** though no run timed the second frame: the first pass is blended for a dark ground, egui's own start, and the second lays all 26,000
  lines out again for the light one. Until that is done the first one shows.
- **egui's own remedy isn't open to us:** `request_discard` shows a pass only once it is right, but `native-egui` allows one pass a frame, since a
  frame does what was asked for.
- **What is left:** the program says its ground before the first pass, which adds something to `App`.

## Evidence

