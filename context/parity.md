# Parity

Every feature of the web client at `capstone-mikoshi` `ce3a365`, from its `docs/client.md`, which says
how each behaves. Only `parity-verifier` moves a row to Pass, with evidence: a test's name, or a
capture's path with its command.

Status: **To do**, **Built** (waiting on the verifier), **Pass**, or **Differs**, an intended
difference with its reason.

## Shell

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| S1 | Header: Contexts, title, search field, Upload, Notices, Signals, Help, Settings | To do | |
| S2 | Side pane docked when wide and a modal drawer when narrow, its collapsed state kept between runs | To do | |
| S3 | Keys: T, /, U, N, F, ?, S, passed over in text fields and under modals | To do | |
| S4 | Regions scroll inside fixed rows; the page itself never scrolls | To do | |
| S5 | Routes as addressable locations with Back and Forward; not-found view | To do | |
| S6 | The location alone sets the selection; `/signals` keeps the last context | To do | |
| S7 | Focus opens on a dialog's first editing control, else its heading; Escape closes | To do | |
| S8 | Glyph buttons show a hint on hover and keyboard focus | To do | |

## Settings and help

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| P1 | Color: four palettes | Pass | By keyboard (Left in the Palette group) and pointer, at 1280 and 390, light and dark, each of catppuccin, everforest, github, zen, and "Default (Zen)" repaints the screen in the next settled frame; a person's set dropped in while running is listed "(yours, N warnings)" and works: `.agent/shots/demo-built/tu-kb2/*-p[1-4]-*.png`, `tu-m1280/`, `tu-m390/`, `tu-drop/`, `tu-choose/`, from `mise run look -- demo-built client --name NAME --env DEMO_THEMES=… --steps .agent/scratch/tokens-use/{kb2,m1280,m390,drop,choose}.steps` (verifier, 2026-12-20). "zen" and "Default (Zen)" are two rows that look the same. |
| P2 | Scheme: light, dark, system | To do | Light and Dark override the system scheme at once, by pointer, at both widths: `tu-m1280/1280-dark-e-scheme-light.png`, `tu-m390/390-light-f-scheme-dark.png`. System was seen only at launch (LOOK_THEME); a change of the system scheme while running is untested. |
| P3 | Space: regular, compact | Pass | compact and Default by keyboard and pointer, at both widths and schemes, apply in the next frame: `tu-kb/1280-light-h-space-left.png`, `tu-m390/390-dark-g-compact.png`, trees beside them (verifier, 2026-12-20). The web's "regular" is shown as "Default". |
| P4 | Type: mono, sans | To do | Not offered until the fonts slice (journal, settings joined to the theme); confirmed absent from the dialog's tree: `tu-open/1280-light.tree.txt`. |
| P5 | Code lines: wrap or scroll | To do | |
| P6 | Preview beside the rows; a choice applies and is stored at once | To do | Fails: no preview beside the rows; applies at once (P1, P3); not stored by any window, since `native-demo` opens no `Disk`; kept only in `mikoshi-state` tests (`every_choice_is_kept_for_the_next_client`). |
| P7 | Keyboard settings | To do | |
| P8 | Help lists the keys | To do | |

## Context tree

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| T1 | Root expanded; children read lazily, a page at a time, with a More row | To do | |
| T2 | Expand, collapse, select, and more by pointer | To do | |
| T3 | Keys: Up, Down, Home, End, Left, Right, Enter, Space; one row in the Tab order | To do | |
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
| C1 | Path, then Context and Chat tabs, the current one marked | To do | |
| C2 | Covered items with name, media type, size, date, and status tone | To do | |
| C3 | Placement mark for an item in a context below | To do | |
| C4 | Page step, page number, and page size | To do | |
| C5 | Loading, empty, and refused states | To do | |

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
| I1 | Name, type, media type, size, creation, and live ingest state | To do | |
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
| L1 | Sessions newest first, More, Saved mark | To do | |
| L2 | First message creates a session and opens it; a refusal gives the text back | To do | |

## Chat session

| # | Feature | Status | Evidence |
|---|---------|--------|----------|
| H1 | Turns as Markdown, with tool calls and outputs | To do | |
| H2 | The answer streams in place; errors show in the alert | To do | |
| H3 | The thread follows its end unless the reader scrolled up | To do | |
| H4 | Answers keep streaming while another view shows | To do | |
| H5 | Composer keys: Enter, Ctrl or Cmd+Enter, Shift+Enter, Escape; none while an input method composes | To do | |
| H6 | Queued messages strip, interrupting and sub-agent ones marked | To do | |
| H7 | Stop, keeping what was committed | To do | |
| H8 | Citations link to items; the Citations dialog lists every occurrence | To do | |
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
| N1 | Popover lists notices with a count on the bell | To do | |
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
| X1 | 390px and desktop widths, with nothing reaching past the pane | To do | Fails in Settings: the shortcuts check box's label runs past the dialog at 390 ("…combinations with C", `tu-open/390-dark.png`, `tu-kb2/390-*-r-largest-scrolled.png`) and touches its border at 1280 (`tu-kb2/1280-light-p1-github.png`). |
| X2 | Light and dark in every palette | To do | |
| X3 | Keyboard reaches every control, with visible focus | To do | Fails: the notices panel's Follow and Dismiss are neither drawn nor in the Tab order (`tu-dismiss/1280-light-a-tab1.tree.txt`); at 390 Largest, the focused "Largest" radio sits half under the dialog's scroll edge (`tu-kb/390-light-i-text-largest.png`). |
| X4 | Accessibility tree names every control, with live announcements; doesn't block completion ([0004](decisions/0004-accessibility-scored.md)) | To do | Settings: each choice is a named radio with its checked state (`tu-open/1280-light.tree.txt`), but each group is a "panel" and focus rests on the panel, not on the checked radio. Notices: the open panel is a landmark named "No notices" with no children while a notice shows (`tu-bad-damaged/1280-light-b-notices.tree.txt`). |
| X5 | Long names, empty, loading, and error states | To do | |
| X6 | The demo walk, end to end, against the local Mikoshi | To do | |
| X7 | A read-only pass over a Mikoshi behind a private certificate authority, with evidence for each system, since each checks certificates its own way | To do | |
