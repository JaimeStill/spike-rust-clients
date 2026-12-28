# The web client's interface, assessed

**Since 2026-12-28 a screen is no longer built to the web client's look** ([0018](decisions/0018-one-design.md)). What this page found still stands as evidence, and its
"Keep" and "Differs" are where M4 starts from. What we design by is in [the design principles](design-principles.md).

What the web client at `capstone-mikoshi` `ce3a365` does well and badly, screen by screen, so that the native client
keeps what a person can do and not the web's weak spots. Written 2026-12-20 for M3's first slice. Colors, contrast, and
spacing values belong to [tokens](tokens.md); they get one line here when they hurt a screen.

## How it was looked at

- **Live,** against the experiment's own Mikoshi on demo data: chrome-headless-shell 159, driven over the DevTools
  Protocol by web-tooling's `browser.js`, with real key and mouse events, at 1280×720 and 390×844, light and dark, the
  default profile (zen, regular, mono). Each capture was opened and looked at. The driver and its step files sit beside
  the captures. `.agent/` isn't committed, so the captures stay on this machine.
- **On the client's own fixtures** for what demo data can't show without a paid model turn: sessions, decisions,
  notices, sub-agents, failed stages, a busy relay, thirty tool rules. Its `scripts/screenshots.sh`, run from a copy of
  `web/` under `.agent/scratch/` (the copy was built there, since the clone is read-only), at 1280 and 390 (720 high).
- No chat message was sent and no file uploaded. One context was created through the client to test a long name and an
  empty list, and then deleted through the client. Nothing else was written.
- The PDF content area is blank in the headless shell, which has no PDF viewer. That is the shell, not a finding.

Captures: `S/` is `.state/shots/interface/`, each `NAME-{1280,390}-{light,dark}.png`. `F/` is
`.state/shots/interface/fixture/`, each `NAME--zen-regular-mono-{light,dark}.png`. Accessibility trees are `S/NAME.ax.txt`.

The standards: the capstone's `STANDARDS.md` and `docs/client.md`, and web-elemental's principles under
`~/architecture/architecture/standards/web-elemental/principles/`: stable-layout, app-keys, dialog-focus,
focused-workspaces, scroll-regions.

## The shell and the context tree

Works:

- Single-key shortcuts shown on each header button as a key cap (T, /, U, N, F, ?, S), passed over in text fields, and
  Help lists them (`S/05-help`). app-keys, followed.
- Escape closes a dialog and focus returns to what opened it (Help, Tool rules). The narrow drawer opens on the tree's
  current row and Escape closes it, back on Contexts (`S/02-drawer-390-*`). dialog-focus, followed.
- The tree is one Tab stop, the current row is marked, and the root expands down to the selected context on a deep link
  (`S/01-context-psyops-1280-*`).
- The page never scrolls; header, path, and tabs stay put. scroll-regions, followed.

Doesn't:

- **Focus is lost after every navigation a person causes.** After Enter in search, Create in New context, and Delete,
  focus is on `<body>` (driver log; `S/30-search`, `S/15-long-empty`, `S/16-after-delete-1280-light`). The next Tab
  starts again at the header. No standard says where focus goes after a route change: dialog-focus covers dialogs
  only. **Silent.**
- **Twelve Tabs to reach a view's content** (Contexts, Search, five header buttons, five context actions, then the
  tree). There is no skip link and no key to move between panes. app-keys is **silent** on moving between regions.
- **The narrow chrome eats half the screen.** At 390 the header takes three rows (title, five buttons, search), then
  the path, the tabs, and a heading that repeats the tab: the item list starts 300 px down an 844 px screen
  (`S/01-context-psyops-390-light`). On the fixture's 720 px session the thread gets 380 px
  (`F/13-session-390px`). scroll-regions names 390 px as the narrow case and is **silent** on how much the fixed rows
  may take.
- **The selected path shows three times** at wide widths: the side pane's head, the view's path, and the search
  placeholder (`S/01-context-psyops-1280-dark`).
- **The side head is two rows, not the one `docs/client.md` describes** (path, then actions beneath). **Not followed**
  (or the doc is stale).
- **The context actions are five unlabelled glyphs**: plus, pencil, a page with an arrow (Move), a bin, and a shield
  (Tool rules). Move's and Tool rules' glyphs don't say what they do; only the hover or focus hint does.
- **"explicit" follows every tree row,** so the one kind that differs, query, is lost in the noise
  (`S/02-drawer-390-dark`). The accessibility name reads "share explicit" (`S/03-root.ax.txt`).
- **Long names break inside a word**: the side head and the view's path break
  `overnight-interc|ept` (`S/15-long-empty-1280-light`, `-390-dark`), and an unknown context's id breaks
  `00000000dea|d` (`S/37-bad-context-1280-light`). stable-layout says a value breaks only between segments:
  **not followed**. It is also **wrong as written**: one segment longer than the line has to break somewhere, and the
  rule names no fallback.
- **An unknown context id isn't "not found"**: the view keeps its tabs, every context action stays enabled, the page
  size select shows 12 (the component's own default, where the service's is 20), and the error says "documents" where
  the heading says "Items" (`S/37-bad-context-1280-light`). An unknown path does get a clean not-found view
  (`S/36-not-found-390-dark`).

## Items and the item view

Works:

- Each row gives name, size, media type, placement ("in tour/multilingual"), date, and a status tone; the list and its
  pager stay in view (`S/01-context-psyops-1280-*`).
- The Stages timeline reads at a glance: a mark per stage, attempt, replica, and the failure's reason in full
  (`F/36-stages-failed-wide`). Retry sits beside the failed state (`F/37-retry-390px`).
- Media plays in place: image, audio, JSON formatted, Markdown rendered; a type it can't show says so and offers a
  download (`S/21-item-image`, `S/22-item-audio`, `S/23-item-json`, `S/24-item-xlsx`).
- An analysis's origin is a plain table with links to its contexts (`F/32-analysis-wide`).

Doesn't:

- **Placeholder text for developers ships in the item view**: "This is the item view's versions and lineage, a
  placeholder. The standing-analyses task fills it…" under every item (`S/22-item-audio-1280-light`,
  `S/24-item-xlsx-1280-light`), and the same in the Citations dialog (`F/16-session-citations-wide`). The capstone's
  STANDARDS.md says a view is finished at both widths: **not followed**.
- **Every row of the list is a Tab stop and a button** (20 stops on a page), though opening it navigates. Its name is
  the whole row, "zip-in-zip.zip completed file 185.4 kB application/zip · in tour/formats Dec 19, 2026, 4:03 PM"
  (`S/03-root.ax.txt`). The tree beside it is one stop with arrows; the two lists behave differently.
- **An item view has no way back but the browser's**: neither tab is marked, and the path names the context and not
  the item (`S/20-item-pdf-1280-light`).
- **Item names break at hyphens at 390,** which is right, but a 120-character name takes eleven lines beside the Delete
  glyph (`F/37-retry-390px`).
- **A list heading repeats the tab** ("Context" tab, "Items" heading; "Chat" tab, "Chat" heading), and an empty list
  says "No documents." and still shows a pager of one page (`S/15-long-empty-1280-light`).
- The JSON at 390 is cut at the box's edge and scrolls sideways inside it; the Code lines setting doesn't reach content
  views, only chat code, schemas, and arguments (`S/23-item-json-390-light`, `docs/client.md`).
- Metadata labels and values sit on different baselines ("Ingest" value 4 px low) (`S/20-item-pdf-1280-light`).

## Uploads

Works: the target is named ("Into share/psyops") and picked in a tree that opens on the selected context; drop or
choose; uploads outlive the dialog (`S/07-upload-1280-light`).

Doesn't:

- **The tree takes the dialog and the drop zone sits at its foot** (`S/07-upload-390-dark`), so the dialog opens on
  the tree row, not on choosing files. dialog-focus says "first control that chooses", which is the tree: the rule is
  followed and **wrong here**, since the person came to upload and the target is usually already right.
- Files in progress were not seen live (no upload was made); the fixture shows no upload page either.

## Search and filters

Works: the header field names the context it searches ("Search share/psyops"), `/` reaches it, Enter searches, the
location holds the query; matches name their item, highlight the words, and say where they matched
(`S/30-search-1280-light`, `F/6-search-wide`). Applied filters are counted on the button and summed up under the
heading (`F/6-search-wide`).

Doesn't:

- **A nonsense query returns 20 confident matches** ("zzqxv nothing here" finds "xv", "ii", a blank page:
  `S/32-search-empty-1280-light`). Nothing shows how strong a match is, so a person can't tell junk from a hit, and
  "20 matches" is a cap, not a count.
- **Metadata matches show as raw records** ("file name: … size: 3228201 bytes kind: ogg route: audio route reason: Ogg
  signature…"), labelled "in content" (`S/30-search-1280-light`). One item appears several times in a row.
- **Filters speak the API**: `created_at`, `ge`, and the summary "created_at ge 2026-11-01 00:00"
  (`F/8-search-filters-wide`, `F/6-search-wide`). The same editor in New context: `route`, `eq`.
- A blank row the height of a line is reserved above the count for the filter summary, even with no filter
  (`S/30-search-1280-light`). stable-layout, followed, at a visible cost.
- The prompt state is one quiet line in an empty view (`S/33-search-prompt-390-light`).

## Chat

Works:

- The thread scrolls between the agent select and the composer, which stay in view (`F/14-session-wide`).
  focused-workspaces, followed.
- **Decisions sit at the end of the agent's thread**, each with its arguments, Approve or Deny, "0 of 2 chosen", a link
  to the other agent still waiting, and one Send (`F/22-session-agents-wide`). A line under the thread says "The answer
  waits for your decisions." This is the best screen of the client.
- The agent select names who waits ("Main agent · decision waiting"); sub-agent results are lines in the main thread
  (`F/26-session-results-wide`).

Doesn't:

- **The thread shows the protocol**: "Function call search call-1", then "Function output search call-1", one row each,
  so two tool uses are four rows of identifiers (`F/14-session-wide`). Sub-agents start as "Function call
  start_subagent call-s".
- **Citations are opaque handles,** `[h1] [h2]`, in the answer and the Citations dialog (`F/16-session-citations-wide`).
- **The session's toolbar is three unlabelled glyphs** (citations, answers, save) (`F/14-session-wide`).
- **Sessions have no names**: "Session of Nov 25, 2026, 8:30 AM" (`F/12-chat-wide`), and a session's view never says
  which one it is.
- The sessions view puts a one-line composer above the list (`S/34-chat-empty-1280-dark`); every composer is one line
  high until typed in. Each message carries a "User" label.
- The agent select clips its own text ("decision wait…") at 1280, where there is room (`F/22-session-agents-wide`).
- The Answers dialog previews an answer with its Markdown stripped and its handles raw (`F/18-session-answers-wide`).

## Tool rules and notices

Works: own rules first, then inherited by ancestor; the default effect of a tool is stated ("Allowed when no rule
decides"); a long target path breaks between segments (`F/52-rules-wide`). Notices: a count on the bell, a popover of
links, a polite live region, no toasts (`F/28-notices-wide`). focused-workspaces, followed.

Doesn't:

- **Tools are named by identifier**: `start_subagent`, `save_analysis`, `relay` (`S/13-rules-1280-light`). A target
  whose path can't be read shows a bare UUID (`F/52-rules-wide`).
- With no rules, an empty region fills the dialog above the form (`S/13-rules-390-dark`): the equal-share rule of
  scroll-regions, followed, leaves a hole.
- **The Notices hint covers the popover's heading** at 390: the tooltip "Notices" sits over the title "Notices"
  (`S/08-notices-390-light`).
- The notice text is a 90-character sentence in one link (`F/28-notices-wide`).

## Context actions

Works: each dialog states its target ("Under share/psyops", "Move share/psyops under the context chosen below", "New
parent: none chosen"), Move's button waits for a choice, Delete opens on its heading (`S/09-new-context`, `S/11-move`,
`S/12-delete`). dialog-focus, followed in all five.

Doesn't: New context shows the filter editor while Explicit is chosen (`S/09-new-context-1280-light`); Move's tree
doesn't open on the context's own branch (`S/11-move-390-dark`); Delete's danger is an outlined button, the same weight
as any other (`S/12-delete-1280-dark`).

## Settings and help

Works: choices apply at once with no Save; the radio groups are named and reachable (`S/06-settings.ax.txt`); Help says
how to pass a key through a screen reader (`S/05-help-1280-light`).

Doesn't:

- **Each row shows one value between arrows** ("◄ zen ►"), so a person can't see the choices without cycling them
  (`S/06-settings-1280-dark`). Underneath they are radios.
- **The preview isn't the app**: a "Nightly build" card with Retry, Deploy, a branch field, and "press Ctrl K to
  search", which this app doesn't bind (`S/06-settings-390-light`).
- "Wait between presses: 1.5 s" isn't explained anywhere on the screen.
- **Help lists seven keys,** not the composer's Enter, Ctrl+Enter, Shift+Enter, and Escape, nor the tree's arrows,
  which the app binds too. app-keys says Help lists every key: **not followed**.

## The signal-flow view

Works: lanes with a shared time axis, open bars, summaries at the line's end (`F/49-signals-wide`).

Doesn't: empty, it says "No job read yet." twice, in the select and the body (`S/35-signals-1280-light`); a long job
name is cut in three places at once (`F/47-signals-390px`); the side pane still offers actions on root, which this view
isn't about.

## Across screens (one line each, for tokens)

- Light: grey cards on a grey page, little contrast between them (`S/01-context-psyops-1280-light`).
- Mono and sans mixed on one screen: headings and lists mono, tree and labels sans.
- Status green and quiet text are faint on the light page (`S/30-search-1280-light`).

## Proposals for the native client

**Decided by the lead, 2026-12-20:** every Keep and Differs below stands, and each screen's slice builds to it. The four
marked For Jaime are questions A6 to A9 in [questions](../context/questions.md), and the slices go on their defaults. Where a
default is only a guess at taste, it is one of the variants Jaime tries in M4.

Parity keeps what a person can do. **Keep** is the web's way; **Differs** is a better way, with its reason; **For
Jaime** is larger.

1. **Keep:** single-key shortcuts on visible key caps, passed over in text fields and under dialogs; Help lists them.
2. **Keep:** dialog focus as dialog-focus states, Escape closes, focus returns to the opener.
3. **Keep:** fixed rows around scrolling regions; the window never scrolls.
4. **Keep:** decisions at the end of the thread, counted, sent together; the line saying the answer waits.
5. **Keep:** notices as a counted bell and a list, never a toast.
6. **Keep:** the Stages timeline, the origin table, and the tree pickers in Move, Upload, and a rule's target.
7. **Differs: focus goes somewhere after every navigation**, to the new view's heading or first result, and stays in
   the search field after Enter. The web drops it on the page, and a keyboard user starts over.
8. **Differs: F6 moves between header, side pane, and view** (the desktop convention); Help lists it. Twelve Tabs to
   the content is too many.
9. **Differs: lists are one Tab stop,** arrows move, Enter opens, as the tree does. Rows are links to the accessibility
   tool, named by the item's name with the rest as its description.
10. **Differs: Help lists every key the client binds,** the composer's and the tree's included.
11. **Differs: no unfinished part ships.** A part that isn't built is absent, not a paragraph for developers.
12. **Differs: long values break between segments, and inside one only when that one segment is longer than the
    line.** The rule the web states can't hold; this one can, and a test can check it.
13. **Differs: a context's kind shows only when it is query.** "explicit" on every row hides the one that matters.
14. **Differs: the item view names the item in its path** (share/psyops › atp-3-53.pdf), and Escape or the path's
    context goes back.
15. **Differs: an empty list says what to do** ("No items in share/psyops" with Upload) and hides its pager; an
    unknown context is the not-found view, with no actions.
16. **Differs: settings show their choices** (a segmented row), the preview shows the client's own items and thread,
    and every setting says what it does.
17. **Differs: tools, fields, and operators have names a person reads** ("Start a sub-agent", "Created on or after"),
    with the identifier as secondary text. The same for the filter summary.
18. **Differs: a tool call and its output are one step** ("Searched share/psyops for 'ghost tapes', 4 results"),
    opened for detail. Citations show the item's name, numbered, not `h1`.
19. **Differs: toolbar glyphs have labels where there is room;** glyph-only with a hint below 48rem. The context
    actions and the session toolbar both.
20. **Differs: Upload opens on Choose files,** the target named with a Change control that opens the tree.
21. **Differs: a hint never covers what its control opened;** it hides while the popover shows.
22. **Differs: New context shows the filter editor only once Query is chosen;** Move opens on the context's branch;
    a destructive action is a filled danger button.
23. **For Jaime: the narrow layout.** A one-row header at 390 (title as a glyph, actions in a menu, search as a
    button that opens a field), and path with tabs in one row, so a view gets about 80% of the height, not 55%.
24. **For Jaime: search's strength.** Show how strong each match is, or drop weak ones, and say "first 20" when the
    list is capped. The score has to come from the service, which may not send it; it is a capstone change if not.
25. **For Jaime: sessions get names** (the first message, or one the model writes), shown in the list and the
    session's view.
26. **For Jaime: the context actions move into a menu** on the side head (or the tree row's context menu), with
    labels, instead of five glyphs. It changes how every context action is reached.
27. **Differs, for M4's variants: the composer keeps the focus when the first message of a new chat opens its
    session.** The web mounts the session's view anew, and so does the native client for parity: the focus goes to its
    heading, and a person who sent the first message loses their place in the composer. Proposed by the focus
    iteration (lead, 2026-12-21); not built. Built, the session would go on in the same view generation
    (`State::visits`), which needs no focus fact.

## What the standards should say (proposals for web-elemental, read-only here)

- stable-layout: the fallback for a segment longer than its line.
- A page for focus after navigation, beside dialog-focus.
- app-keys: a key to move between regions, and "every key" spelled out to include composer and list keys.
- scroll-regions: a budget for fixed rows at the narrow case, and empty regions that don't reserve their share.
