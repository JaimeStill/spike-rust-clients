# Parity

Every feature of the web client at `capstone-mikoshi` `ce3a365`, from its `docs/client.md`, which says
how each behaves. Only `parity-verifier` moves a row to Pass, with evidence: a test's name, or a
capture's path with its command.

Status: **To do**, **Built** (waiting on the verifier), **Pass**, or **Differs**, an intended
difference with its reason.

## Shell

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| S1 | Header: Contexts, title, search field, Upload, Notices, Signals, Help, Settings | Pass | Shell (m3-shell 845136d): all eight present and named at both widths; the search placeholder names the context; at 390 search takes its own row (`.state/shots/app/use-open/*`); actions unchecked; Upload disabled at the root with no reason (verifier, 2026-12-20). Built (m3-chrome): the web's order, glyphs, keys and sizes; search and actions on their own rows at 390; web beside ours: `.state/shots/compare/{main,help,settings}-{1280,390}-{light,dark}.png`. Upload stays disabled, since its dialog isn't built. The icons are bold until m3-paths mends issue 45. Passes (m3-chrome aa6d5a7, verifier 2026-12-22): order, rows, sizes, alignment and contrast as the web's at both widths, light and dark (`.state/shots/vfy-pairs/main-*.png`), and at Largest at 390; a long context's name ends in an ellipsis before the `/` key, and further along with the key gone while the field has the focus (`vfy-pairs/long-*.png`, `.state/shots/vfy/{r2-long1280,r2-long390,r2-longbig}/`). Upload stays disabled, saying why, until its dialog. |
| S2 | Side pane docked when wide and a modal drawer when narrow, its collapsed state kept between runs | Pass | Docked at 1280; at 390 a drawer over a scrim that opens with focus on the current row (`t`) and closes on a selection; the docked pane collapsed by Contexts stays collapsed after Ctrl+Q and a relaunch (`"contexts": false`): `.state/shots/app/use-k390/390-*-a-t.*`, `app/use-m390b/390-*-{b-expand,c-select}.png`, `app-restart/use-collapse/1280-light-{c-pane-collapsed,d-second}.png` and its log, from `mise run look -- app-restart client --name use-collapse --width 1280 --theme light --steps .agent/scratch/shell-use/collapse.steps` (verifier, 2026-12-20). |
| S3 | Keys: T, /, U, N, F, ?, S, passed over in text fields and under modals | Pass | Built (m3-chrome): `chrome::each_key_does_what_its_control_in_the_header_does_from_anywhere_but_a_field_or_under_a_dialog`, at both widths. U does what Upload's button does now: nothing but say why. Passes (m3-chrome aa6d5a7, verifier 2026-12-22), at both widths: all seven keys; text in the search; passed over under Settings, Help and the drawer; not with Control, Alt or Meta (Super), which types nothing in the search either; a plain key works again after Super was let go in another window, or pressed there (`.state/shots/vfy/{r2-keys,r2-meta,r2-supera,r2-superb,r2-superc}/`). At bc4dfb0: a held T acts once; passed over in New context's Name and under Delete; with the check box off none acts, and Ctrl+Q still closes (`.state/shots/vfy/{hold1530,off1280,off390,dlg1280,dlg390,rd1280}/`). |
| S4 | Regions scroll inside fixed rows; the page itself never scrolls | To do | Fails in the shell: at 390 the root's item list does not scroll (10 notches at 200,500 change nothing), so Next page and the page size stay cut off below the window: `.state/shots/app/use-m390b/390-light-a-list-scrolled.png` (.agent/review/shell-use.md F1). Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): the root's list now scrolls at 390 to Next page and the page size (`.state/shots/tu6/scroll390/390-*-{b,c}-*.png`); the Items heading and Context and Chat scroll away with it, where the web keeps the path and tab row fixed. |
| S5 | Routes as addressable locations with Back and Forward; not-found view | To do | |
| S6 | The location alone sets the selection; `/signals` keeps the last context | To do | |
| S7 | Focus opens on a dialog's first editing control, else its heading; Escape closes | Built | Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): Settings opens on the checked palette and the 390 drawer on the current row; Escape returns focus to Settings and to Contexts (`.state/shots/tu6/modal1280/1280-*.log`, `tu6/kb390/390-*.log`). Other dialogs untried. Built (m3-chrome): Settings on Color, Help on its heading, Escape back (`focus::a_dialog_opens_on_its_first_control_and_gives_the_focus_back_to_what_had_it`). Holds for every dialog there is (m3-chrome bc4dfb0, verifier 2026-12-22), at both widths: Settings opens on Color, Help, Delete context and Delete item on their headings, New context and Rename on Name, the drawer on its current row; Escape closes each and gives the focus back to what had it, inside the drawer too (`.state/shots/vfy/{keys,dlg1280,dlg390,rd1280,rd390,idel1280,idel390}/*.tree.txt`). Citations and Answers too, on their headings, at 1280 (m3-chrome aa6d5a7, `.state/shots/vfy/r2-sess/`). Stays Built for the dialogs not reached or not there yet: Upload, Move, Tool rules, Filters, Events. |
| S8 | Glyph buttons show a hint on hover and keyboard focus | Pass | Built (m3-chrome): `chrome::a_glyph_s_name_shows_after_half_a_second_of_the_pointer_or_the_keyboard_and_goes_with_it`, and in the components' own crate `hint::a_glyph_s_name_shows_once_a_person_has_rested_on_it_for_half_a_second`; a glyph's button can be shown only with its hint, and the contract refuses one whose glyph can't be seen; `.state/shots/pv/hint/1280-light.png`. The web's Escape that dismisses a hint isn't there. Passes (m3-chrome bc4dfb0, verifier 2026-12-22): each of the header's six glyph buttons by pointer, at both widths, light and dark, the disabled Upload's among them, and by Tab at 1280, whole inside the window, gone when the pointer leaves; Close in a dialog by Tab (`.state/shots/vfy/{hint1280,hint390}/`). Again (m3-chrome aa6d5a7, verifier 2026-12-22), drawn by the frame's end: the same (`.state/shots/vfy/{r2-hint1280,r2-hint390}/`). A pane action is words, not a glyph, until its own rows. |

## Settings and help

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| P1 | Color: four palettes | Pass | By keyboard (Left in the Palette group) and pointer, at 1280 and 390, light and dark, each of catppuccin, everforest, github, zen, and "Default (Zen)" repaints the screen in the next settled frame; a person's set dropped in while running is listed "(yours, N warnings)" and works: `.state/shots/demo-built/tu-kb2/*-p[1-4]-*.png`, `tu-m1280/`, `tu-m390/`, `tu-drop/`, `tu-choose/`, from `mise run look -- demo-built client --name NAME --env DEMO_THEMES=… --steps .agent/scratch/tokens-use/{kb2,m1280,m390,drop,choose}.steps` (verifier, 2026-12-20). "zen" and "Default (Zen)" are two rows that look the same. Settings (m3-settings 115b0c1, verifier 2026-12-21): zen is now listed once, as "zen (default)", and Left on it wraps to the last palette, Right on the last back to zen, in the real app at both widths, light and dark (`.state/shots/su/sizes/*-{g,h}-*.tree.txt`; .agent/review/settings-use.md). The row has a new form since (m3-chrome), so it waits on the verifier again: one value between arrows, zen, github, catppuccin, everforest. Passes (m3-chrome bc4dfb0, verifier 2026-12-22): github, catppuccin, everforest and zen, round both ways, by L, H, Right and by its arrows with the pointer, at both widths; the whole screen changes at once, and the file with it while the app runs (`.state/shots/vfy/{choices,ptr1280,ptr390}/`, the file's changes in each `.log`); beside the web's in light and dark (`.state/shots/vfy-pairs/palette-*.png`). |
| P2 | Scheme: light, dark, system | Pass | Light and Dark override the system scheme at once, by pointer, at both widths: `tu-m1280/1280-dark-e-scheme-light.png`, `tu-m390/390-light-f-scheme-dark.png`. System was seen only at launch (LOOK_THEME); a change of the system scheme while running is untested. Built (m3-chrome): the desktop portal's `color-scheme`, read at the start and followed by its signal: `appearance::portal::tests::the_scheme_is_told_as_it_is_and_as_it_changes_until_what_follows_it_is_dropped`, a portal that is slow, silent at first, or without `ReadOne` is followed too (`appearance::portal::tests::a_portal_{slower_than_a_window_waits_for_is_told_when_it_answers,that_never_says_what_the_scheme_is_is_still_heard_when_it_changes,of_the_first_version_is_read_by_what_it_has}`), `settings::the_system_s_scheme_shows_at_once_where_it_is_chosen_and_changes_nothing_where_another_is`. LOOK_THEME stands in for it from the first frame, and the portal is then not asked: `settings::a_named_scheme_stands_in_for_the_system_s_from_the_first_frame_and_no_other_name_does`. Not seen in the running app on a real desktop's change; Windows and macOS have no source yet and stay light. Passes on Linux (m3-chrome bc4dfb0, verifier 2026-12-22): light, dark, system by keys and pointer at both widths, on disk at once and after a restart (`.state/shots/vfy/{choices,ptr1280,ptr390}/`). The running app follows a change of the system's scheme, seen with a stand-in portal on the sandbox's own bus: dark, light, dark, no preference (light); with Settings open too; light, chosen, stays through two changes, and system again shows the newest (`.state/shots/vfy/{portal,portal390,portalset}/`, the signals' times in each `.log`; `vfy/how/portal.py`, `--env PORTAL=1,9:2,15:1,21:0`). macOS and Windows are issue 90. |
| P3 | Space: regular, compact | Pass | compact and Default by keyboard and pointer, at both widths and schemes, apply in the next frame: `tu-kb/1280-light-h-space-left.png`, `tu-m390/390-dark-g-compact.png`, trees beside them (verifier, 2026-12-20). The web's "regular" is shown as "Default". Re-seen in the real app, m3-settings 115b0c1: one Tab stop, focus on the checked "Default" (`.state/shots/su/open/*-c-tab2.tree.txt`). The row has a new form since (m3-chrome), so it waits on the verifier again: regular, compact. Passes (m3-chrome bc4dfb0, verifier 2026-12-22): by L and by pointer at both widths, at once, on disk while the app runs, and after a restart (`.state/shots/vfy/{choices,sp1280,sp390}/`). |
| P4 | Type: mono, sans | Pass | The default, mono, is drawn as the web's (step 3: the interface in the desktop's `ui-monospace`, Adwaita Mono here, the tree in sans; `.state/shots/drawing/1280-dark-web-over-native.png`); the Type setting isn't offered yet (settings at parity). Built (m3-chrome): the Type row, mono and sans, applied and kept: `.state/shots/app-restart-built/choose/1280-light-{chosen,after}.png`. Passes (m3-chrome bc4dfb0, verifier 2026-12-22): by L and by pointer at both widths, at once, on disk while the app runs, and after a restart; sans as the web's, the values still in mono (`.state/shots/vfy/{choices,ptr1280,ptr390}/`, `.state/shots/vfy-web/sans-*.png`). |
| P5 | Code lines: wrap or scroll | Pass | Built (m3-chrome): the setting's row, wrap and scroll. That code follows it is the transcript's. The setting passes (m3-chrome bc4dfb0, verifier 2026-12-22): by Right and by pointer at both widths, on disk while the app runs, and after a restart (`.state/shots/vfy/{choices,ptr1280,ptr390}/`). Code's own lines are to be seen with H1. |
| P6 | Preview beside the rows; a choice applies and is stored at once | Pass | Fails: no preview beside the rows; applies at once (P1, P3); not stored by any window, since `mikoshi-preview` opens no `Disk`; kept only in `mikoshi-state` tests (`every_choice_is_kept_for_the_next_client`). Shell: each choice is now on disk while the app runs (`.state/shots/app-atonce/use-atonce/1280-light.log`) and survives Ctrl+Q and SIGTERM (`app-restart/use-restart`, `app-signal/use-signal`); the preview is still missing (.agent/review/shell-use.md). Settings (m3-settings 115b0c1, verifier 2026-12-21): a choice is on disk at once and kept across Ctrl+Q and a relaunch; a later format and an unknown key survive it; `"palette":"default"` reads as zen and is left byte for byte (`.state/shots/su-restart/{later,default,fresh}/*.log`, `mise run look -- su-restart NAME --steps .agent/scratch/settings-use/steps/NAME.steps --env SEED_SETTINGS=…`). Still no preview. Built (m3-chrome): the preview beside the rows, below them where there is no room; a choice shows in the next frame and is there after a restart: `.state/shots/app-restart-built/choose/1280-light-{chosen,after}.png`. Passes (m3-chrome bc4dfb0, verifier 2026-12-22): the preview beside the rows at 1280, below them at 390, as the web's (`.state/shots/vfy-pairs/settings-*.png`); each choice of the six rows, by arrows, by H, J, K, L and by pointer, shows in the preview and the page at once, and is in the file while the app still runs, then after Ctrl+Q and a relaunch (`.state/shots/vfy/choices/*.log`, `*-after.*`; `vfy/how/`). At Largest at 390 words break: see P8. |
| P7 | Keyboard settings | Differs | The shortcuts' check box is built. The web's "Wait between presses" is left out: it is for sequences of two keys, and neither client has one. Text size is a sixth row of ours, where a browser zooms. Jaime accepted leaving the wait out, 2026-12-22. The check box, checked (m3-chrome bc4dfb0, verifier 2026-12-22): by Space and by pointer, stored at once; off, no character key acts and Help says so (`.state/shots/vfy/{box,off1280,off390}/`). |
| P8 | Help lists the keys | Pass | Built (m3-chrome): the page's keys from the one list the page hears, each with "off" where the setting turns them off: `chrome::the_help_lists_the_keys_the_page_hears_and_says_which_the_settings_turn_off`. Passes (m3-chrome eaf1897, verifier 2026-12-22): seven keys, the note, focus on the heading, and "off" beside each when off, as the web's at both widths, light and dark (`.state/shots/vfy-pairs/help-*.png`, `.state/shots/vfy/{r3-open,r3-off,box}/`). Where it is taller than its window, at Largest at 390 or at 390 by 500, Tab reaches its body, ringed, and Up, Down, Page Up, Page Down, Home, End and Space scroll it to the note's last line; words stay whole (`vfy/r3-bigset/`). It opens at its top after Settings was scrolled to its end, and Settings on Color after Help was; reopened, it is where it was left, as the web's (`vfy/{r3-bothbig,r3-both500}/`, `vfy-pairs/help-after-settings-390x500-light.png`). |

## Context tree

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| T1 | Root expanded; children read lazily, a page at a time, with a More row | Pass | Tree (m3-tree 05445b4, verifier 2026-12-21): a context with 600 children opens on 20 and a More row; Enter on More reads the next page and moves focus to its first child, as the web does; all 600 opened by keyboard with an AT-SPI listener, each key still answered in the 0.6 s step of a small tree (`.state/shots/tu6/large/1280-dark-b-many-open.tree.txt`, `tu6/more/1280-light.log`, `tu6/all2/1280-dark.log`, `…-b-all-open.tree.txt`; `mise run look -- tu6 client --name all2 --width 1280 --theme dark --tree --env WATCH=1 --env WATCH_SCRIPT=listen.py --steps .agent/scratch/tree-use/steps/all2.steps`, target in `.agent/look-targets.sh`; .agent/review/tree-use.md §2). |
| T2 | Expand, collapse, select, and more by pointer | To do | Shell: chevron expands and collapses, row selects, at both widths (`.state/shots/app/use-m1280`, `app-restart/use-collapse/1280-light-b-collapsed.png`, `app/use-m390b`); "more" not reachable on this data. |
| T3 | Keys: Up, Down, Home, End, Left, Right, Enter, Space; one row in the Tab order | Pass | Shell: Down, Right (expands), Return (selects), and the tree as one Tab stop seen at both widths (`.state/shots/app/use-kb`, `use-k390`); Up, Home, End, Left, Space untried. Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): Up, Down, Home, End, Left (to parent, then collapse), Right (expand, then first child), Space and Return (select); one Tab stop (Shift+Tab in, out to Tool rules, Tab out to the view); in the drawer Tab cycles inside it; at 1280 and 390, light and dark, at all five text sizes, each row heard with posinset and setsize (`.state/shots/tu6/kb/1280-*.log` and `-{d..o}-*.png`, `tu6/kb390/`, `tu6/sz-{small,large,larger,largest}-{1280,390}/`; steps `.agent/scratch/tree-use/steps/{kb1280,kb390,sz1280,sz390}.steps`). |
| T4 | Expands down to the selected context on a deep link or restart, reading further pages | To do | |
| T5 | Kind shown; a query context doesn't expand | To do | |

## Context actions

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| A1 | New explicit context | To do | |
| A2 | New query context with the filter editor, refused conditions marked | To do | |
| A3 | Rename | To do | |
| A4 | Move, with a tree picker of its own | To do | |
| A5 | Delete, confirming the descendant count, asking again when it changed | To do | |
| A6 | New context disabled on a query context, with the reason; root offers New alone | To do | |
| A7 | Refusals show in the dialog, which stays open | To do | |
| A8 | The tree updates in place after each change | To do | |

## Context view

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| C1 | Path, then Context and Chat tabs, the current one marked | To do | Fails in the shell: an "Items" heading, no path; Context and Chat are links, neither marked current (`.state/shots/app/use-open/1280-light.png`, .agent/review/shell-use.md F3). |
| C2 | Covered items with name, media type, size, date, and status tone | To do | Fails in the shell: each item is a bare name link, no media type, size, date, or status (`.state/shots/app/use-open/1280-light.png`). |
| C3 | Placement mark for an item in a context below | To do | |
| C4 | Page step, page number, and page size | To do | Fails in the shell: step buttons and page size present, no page number; at 390 both are out of reach (S4). |
| C5 | Loading, empty, and refused states | To do | Fails in the shell: loading shows only as "Reading more" in the tree; an unreachable service shows a raw transport string as a tree item, and nothing in the main pane but Try again; at 390 no reason shows (`.state/shots/app/use-closed/*`, .agent/review/shell-use.md F8). Telling (m3-telling 70a108e): a closed port now shows the banner in the main pane at both widths, with the view's reason and a Try again that fits at 390 (`.state/shots/tu/closed/390-*-b-tab2.png`); the reason is still the raw transport string, in the view and as the tree item "Try again: network error: client error (Connect): ...". |

## Uploads

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| U1 | Target picked in a tree, opening on the selected context | To do | |
| U2 | Files picked or dropped; a row each with bytes sent and Cancel | To do | |
| U3 | Resumable, in chunks, with `Repr-Digest`; resumes from the server's offset after a restart | To do | |
| U4 | Completed item placed once; already placed says so | To do | |
| U5 | Uploads outlive the dialog | To do | |
| U6 | Query or unreadable target disabled with a note | To do | |

## Item view

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| I1 | Name, type, media type, size, creation, and live ingest state | To do | Fails in the shell: the item view shows its name and Save to disk, Delete, Stages, nothing else (`.state/shots/app/use-m1280/1280-light-c-open-item.png`). |
| I2 | Content: Markdown, formatted JSON, plain text | To do | |
| I3 | Content: image | To do | |
| I4 | Content: PDF | To do | |
| I5 | Content: audio and video playback | To do | |
| I6 | Unknown type shows as text or offers a download | To do | |
| I7 | Stages timeline, live, with attempts, replica, batches, and failure reason | To do | |
| I8 | Stages open while ingest runs and close when it ends, unless toggled | To do | |
| I9 | Retry on a failed, cancelled, or incomplete ingest | To do | |
| I10 | Delete, naming the contexts that lose the item | To do | |
| I11 | Analysis origin: saved answer, extraction, and bound analysis, with links | To do | |

## Search

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| Q1 | Header field names the context; Enter searches it; blank does nothing | To do | |
| Q2 | Matches: one per hit and item, with a snippet around the query | To do | |
| Q3 | Each query and Apply is a history entry; abandoned reads are cancelled | To do | |
| Q4 | Filters dialog: six fields, each with its own operators and value editor | To do | |
| Q5 | Filter validation and server-refused conditions marked | To do | |
| Q6 | Applied filters counted and summed up, times in local time | To do | |
| Q7 | Lexical-only reason | To do | |
| Q8 | Empty, prompt, and refused states | To do | |

## Chat sessions

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| L1 | Sessions newest first, More, Saved mark | Built | Built (m3-ask): mikoshi-screens' `sessions::{each_session_says_when_it_was_made_and_used_and_whether_it_is_saved,what_there_is_to_say_of_the_list_is_said_under_its_heading,the_button_for_more_keeps_the_focus_while_they_are_read}`; `.state/shots/app/list3-{1280,390}/` beside `.state/shots/ask-web/list-*.png`. |
| L2 | First message creates a session and opens it; a refusal gives the text back | Built | Built (m3-ask): mikoshi-state's `live_chat::{the_first_message_makes_its_session_once,a_first_message_whose_session_isn_t_made_comes_back_with_why}` and `kept::*`, mikoshi-screens' `sessions::a_first_message_that_is_refused_comes_back_with_the_reason`; done on the real service, `.state/shots/app/real1/`. Every refusal was the stand-in's. |

## Chat session

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| H1 | Turns as Markdown, with tool calls and outputs | Built | Built (m3-ask): each part of a turn in the web's order, titled as the web titles it, calls, outputs and reasoning folded; JSON set out by line; what can't be read, and a speaker this client doesn't know, shown as such: mikoshi-screens' `session::every_part_of_a_turn_shows_in_its_order_and_nothing_goes_missing`, `session::a_call_that_gave_thousands_of_brackets_costs_little_more_than_they_do`. Beside the web's: `.state/shots/app/ask1-{1280,390}/*-session.png` and `.state/shots/ask-web/session-*.png`. |
| H2 | The answer streams in place; errors show in the alert | Built | Built (m3-ask): mikoshi-screens' `session::an_answer_shows_as_it_comes_and_each_thing_once` and `session::why_something_failed_is_shown_in_the_service_s_words_and_what_was_said_stays`; `.state/shots/preview/ask-working-*/`, `ask-failing/`, `ask-failed/`. Two real answers watched from the question to the end: `.state/shots/app/real1/` and `real2/`. Every failure was made up. |
| H3 | The thread follows its end unless the reader scrolled up | Built | Built (m3-ask), on both backends: `replacing::{a_reader_s_place_stays_through_each_change,opening_a_step_moves_nothing_above_it_and_the_end_is_followed_again,the_keys_of_a_page_move_a_conversation_and_its_end_follows}` in native-components. A person who sends goes to the end. |
| H4 | Answers keep streaming while another view shows | Built | Built (m3-ask): mikoshi-screens' `session::an_answer_goes_on_while_another_view_shows`. |
| H5 | Composer keys: Enter, Ctrl or Cmd+Enter, Shift+Enter, Escape; none while an input method composes | Built | Built (m3-ask): mikoshi-screens' `session::the_composer_s_keys_send_queue_interrupt_and_stop`, mikoshi-state's `focus::an_input_methods_enter_and_escape_do_nothing_more`; `.state/shots/app/ask2-1280/`, and with pinyin `.state/shots/preview/ime/`: its Enter takes the letters, the next one sends. Queueing, interrupting and Escape were tried on the stand-in alone. |
| H6 | Queued messages strip, interrupting and sub-agent ones marked | To do | |
| H7 | Stop, keeping what was committed | Built | Built (m3-ask): mikoshi-state's `chat::stopping_keeps_the_words_and_hears_no_more`, `live_chat::stopping_hangs_up_and_so_does_dropping_the_client`, and `kept::*`, which stops at every step of a turn. On the stand-in alone: no real answer was stopped. |
| H8 | Citations link to items; the Citations dialog lists every occurrence | Built | Built (m3-ask): mikoshi-screens' `session::{a_citation_opens_its_item_and_only_a_page_of_the_web_opens_in_the_browser,what_a_citation_leads_to_shows_by_its_name_where_it_is_known}` and `sessions::the_citations_list_every_place_under_its_handle`; a real answer's citation followed to its item, `.state/shots/app/use390/`, and its dialog, `.state/shots/app/{big390,low390b}/`, beside `.state/shots/ask-web/citations-*.png`. |
| H9 | Agent select with status; one agent's thread at a time, kept in the location | To do | |
| H10 | Sub-agent result lines, live and after a reload | To do | |
| H11 | Messages sent to a sub-agent; ended ones disable the composer | To do | |
| H12 | Decisions: approve, deny with a note, always allow, sent together; the draft survives switching | To do | |
| H13 | Save and unsave the session, with the expiry hint | To do | |
| H14 | Answers dialog: save a turn as an analysis, named or by default | To do | |

## Tool rules

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| R1 | Own rules listed and removed | To do | |
| R2 | Add a rule by tool and effect, with a target picked in a tree for `start_subagent` | To do | |
| R3 | Inherited rules by ancestor, nearest first | To do | |
| R4 | Refusals shown; the form keeps its contents | To do | |

## Notices

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| N1 | Popover lists notices with a count on the bell | Pass | m3-telling 70a108e, verifier 2026-12-21: N opens it on the bell ("Notices, 3"), each notice a link with its Dismiss, "No notices" when empty, at 1280 and 390, light and dark (`.state/shots/tu/notices-kb/*-b-open.png`, `*-h-after-last.png`; `mise run look -- tu notices-kb --tree --steps .agent/scratch/telling-use/kb.steps`, target and scenario in `.agent/look-targets.sh`, `.agent/scratch/telling-use/run.sh notices`). Beyond the web client: Dismiss, by keyboard and pointer. A click outside doesn't close it (`notices-ptr/1280-light-e-click-outside.png`). |
| N2 | A waiting decision sets one per session, announced once, linking to the right agent | To do | |
| N3 | Clears once nothing waits | To do | |

## Signal flow

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| F1 | Live relay read from the end, resuming from its cursor | To do | |
| F2 | Job select, named by file, latest shown until a person chooses | To do | |
| F3 | Waterfall with seven lanes, open bars growing | To do | |
| F4 | Queue and retry pressure lines | To do | |
| F5 | Events dialog with every event, following its end | To do | |

## Across every view

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| X1 | 390px and desktop widths, with nothing reaching past the pane | To do | Fails in Settings: the shortcuts check box's label runs past the dialog at 390 ("…combinations with C", `tu-open/390-dark.png`, `tu-kb2/390-*-r-largest-scrolled.png`) and touches its border at 1280 (`tu-kb2/1280-light-p1-github.png`). Shell: the root list cut off at 390 (S4); the demo text "This screen shows only sessions." on every view, clipped at Larger (`.state/shots/app-restart/use-restart/1280-light-b-second.png`). Settings (m3-settings 115b0c1, verifier 2026-12-21): mended; at every text size, 1280 and 390, light and dark, nothing is cut or touches the dialog's edge, and the shortcuts label wraps (`.state/shots/su/open/`, `su/sizes/`, `.agent/scratch/settings-use/crops/1280-light-f-tab5-dialog.png`). The shell's failures stand. Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): the tree, the drawer, and Settings at 1280 and 390, light and dark, at all five sizes: nothing cut, long names wrap in the drawer, Settings at 390 drawn alone and scrolled to its last control at Largest (`.state/shots/tu6/sz-*/`, `tu6/modal390-largest/390-*-{a,b}-*.png`). Settings and Help are states of the contract at every width (m3-chrome): `contract::drawn::*::the_settings*`, `the_help`; the check box's label breaks inside the dialog at 390. |
| X2 | Light and dark in every palette | To do | Shell: in everforest dark, disabled Upload and Tool rules look like enabled buttons (`.state/shots/app-signal/use-signal/1280-light-b-second.png`). Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): fails: the chosen tree row is tinted magenta (`srgb(49,41,47)` on 25,25,25 in zen dark), the web's cyan (`srgb(41,49,50)`), since `Roles::default` keeps web-foundation's magenta accent and the client never sets cyan as `web/src/app.css` does (`.state/shots/tu6/kb/1280-dark-m-return-select-share.png` at 250,191 beside `.state/shots/interface/01-context-psyops-1280-dark.png` at 250,338; tree-use F1). A disabled control has the page's ground and faint text now, as the web's (m3-chrome). |
| X3 | Keyboard reaches every control, with visible focus | To do | Fails: the notices panel's Follow and Dismiss are neither drawn nor in the Tab order (`tu-dismiss/1280-light-a-tab1.tree.txt`); at 390 Largest, the focused "Largest" radio sits half under the dialog's scroll edge (`tu-kb/390-light-i-text-largest.png`). Notices (m3-telling 70a108e, verifier 2026-12-21): the earlier failure is mended: each link and its Dismiss are in the Tab order with focus drawn; after Enter on Dismiss the focus goes to the next notice, the last to the bell, Escape back to where it was (`.state/shots/tu/notices-kb/*-{c,d,e,f,h}-*.png` and `.tree.txt`). Settings (m3-settings 115b0c1, verifier 2026-12-21): mended; one Tab stop per group, focus on the checked option, arrows wrap, the ring whole and in view at every stop at Largest at 390, and the warnings a stop that Up, Down, Page Up, Page Down, Home, and End scroll to the last line (`.state/shots/su/sizes/*-{f..o}-*.png`, `su/pale/*-{b..g}-*.png`). Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): the tree and both modals pass by keyboard alone: 30 Tabs and 30 Shift+Tabs in Settings stay in it, a click beneath changes nothing (`.state/shots/tu6/modal1280/`). The focused row is brought whole into the settings' view at every text size (m3-chrome): `settings::the_focus_stays_in_view_as_each_choice_is_made_at_every_text_size`. |
| X4 | Accessibility tree names every control, with live announcements; doesn't block completion ([0004](../docs/decisions/0004-accessibility-scored.md)) | To do | Settings: each choice is a named radio with its checked state (`tu-open/1280-light.tree.txt`), but each group is a "panel" and focus rests on the panel, not on the checked radio. Notices: the open panel is a landmark named "No notices" with no children while a notice shows (`tu-bad-damaged/1280-light-b-notices.tree.txt`). Shell: landmarks Header, Contexts, and "Session" (the main region, misnamed on the context and item views); the frame unnamed; tree items lack expanded state and levels, so the hierarchy is flat; a network error is a tree item, not announced (`.state/shots/app/use-open/1280-light.tree.txt`, `use-m1280/1280-light-c-open-item.tree.txt`, `use-closed/1280-light.tree.txt`, .agent/review/shell-use.md F10, F11). Telling (m3-telling 70a108e, verifier 2026-12-21, an AT-SPI listener beside the app, `.agent/scratch/telling-use/listen.py`): "Can't reach the service" is an `object:announcement`, once while it holds; a refusal twice is announced twice; three things told together are one status; each Dismiss's description is its notice. Fails: the read-only status in the first tree raises no event at launch (`.state/shots/tu/readonly/1280-light.log`); the unreachable reason is a raw transport string (`tu/closed/*.log`). Settings (m3-settings 115b0c1, verifier 2026-12-21, `.agent/scratch/settings-use/watch.py` beside the app): focus is heard on the checked option, but its place is one too high and the set's size is missing (zen, the first, is `posinset 2`; Largest, fifth of five, `posinset 6`; no `setsize`): `native/native-toolkit/src/toolkit.rs:811-812` gives AccessKit a one-based position, where it takes zero-based, and the size on each option, where it reads the container's. The status keeps the first palette's "worse adds 18 warnings" and never tells a later choice while that one is shown (`.state/shots/su/pale/390-light.log`). .agent/review/settings-use.md F1, F2. Tree (m3-tree 05445b4, verifier 2026-12-21, .agent/review/tree-use.md): mended: the frame is named "Mikoshi", the main region by its view ("Context"), rows nested in groups with posinset/setsize, and an open dialog or drawer is the only thing under the frame (`.state/shots/tu6/modal1280/1280-light-a-settings.tree.txt`, `tu6/modal390-regular/390-light-d-drawer.tree.txt`). Level and expanded still don't reach AT-SPI (adapter; milestones). |
| X5 | Long names, empty, loading, and error states | To do | Fails in the shell: see C5. |
| X6 | The demo walk, end to end, against the local Mikoshi | To do | |
| X7 | A read-only pass over a Mikoshi behind a private certificate authority, with evidence for each system, since each checks certificates its own way | To do | |
