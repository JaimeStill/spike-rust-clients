# The page is declared by region

2026-12-23, `m3-page-regions` (issue 123).

The page that a tool, the keyboard and the tests are given was made in two steps that undid each other: the state laid
every stop out in one list, and the screen built the regions again from it, with nine variables for what was open or
still to be said. Now the state has the page's parts (`Part::ALL`: the header, the notices, the side pane, the main view,
the dialog) and gives the controls of each; all of them joined are Tab's order, which so keeps one owner (C14a). The
screen declares each part as a region, and what is in one is declared beside what draws it: `pane`, `dialog`, and `view`,
which hands on to a session, the sessions, an item, or a list of items or matches. None of the nine is left. The views'
own went too, since each view only has to be divided where its first row, message or button stands.

- **It changes no behavior.** Every page that the tests of the screens, the preview and the app declare was written down
  as text, on `main` at 3d8b930 and after, with a sweep over the made-up service's states and what opens over each, wide
  and narrow: 7,052 pages, 5,795 of them distinct. They are the same, node for node, but for one frame of
  `what_the_service_answers_reaches_the_screen_by_the_frames_alone`, whose pages depend on which answer comes first.
- Of the old code's branches the capture reached all but two, which nothing can reach: a dialog that something follows,
  and rows that a control follows. A third needed a state of its own, a dialog over an item that isn't read yet.
- The capture is gone again: kept, it would fail at every change of a word. What stays is
  `mikoshi-preview`'s `page` test, over the made-up service's states: the parts are there once, in `Part::ALL`'s order,
  no id is there twice, and the state's controls are all there, in its order. Three faults were injected, and each was
  seen: two parts in the other's place, the heading said twice, and the dialog's button left out.
- **What is only said was held by nothing once the capture was gone.** This entry first claimed that the screens' own
  tests held it, which nobody had tried. The review injected eleven faults, and seven went unseen, all of where something
  said stands: which context is chosen after the button that moves there, how a list stands after what turns the pages.
  `what_is_said_is_heard_where_it_belongs_among_the_controls` holds it now: 21 states, each with every region of a part
  and the controls they stand by, in the order a person hears them. It sees all seven. No case has the banner of a client that only reads.
- Found, and left as it is: a context with no items says "No documents." after what turns the pages, where the web client
  says it first ([issue 152](https://github.com/JaimeStill/spike-rust-clients/issues/152)).
- The dialogs of uploads and of tool rules have rows in the state and none on the page, since no control opens them yet.
  The test leaves both out; the change that draws one puts it in.
- **A capture that isn't there compares as empty, and not as the same.** The first run of the new code had no capture in
  it, since `mise`'s Python doesn't run in a folder that isn't trusted. It was seen because the files were compared, and
  not only counted.
