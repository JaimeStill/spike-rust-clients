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
| P1 | Color: four palettes | To do | |
| P2 | Scheme: light, dark, system | To do | |
| P3 | Space: regular, compact | To do | |
| P4 | Type: mono, sans | To do | |
| P5 | Code lines: wrap or scroll | To do | |
| P6 | Preview beside the rows; a choice applies and is stored at once | To do | |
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
| X1 | 390px and desktop widths, with nothing reaching past the pane | To do | |
| X2 | Light and dark in every palette | To do | |
| X3 | Keyboard reaches every control, with visible focus | To do | |
| X4 | Accessibility tree names every control, with live announcements; doesn't block completion ([0004](decisions/0004-accessibility-scored.md)) | To do | |
| X5 | Long names, empty, loading, and error states | To do | |
| X6 | The demo walk, end to end, against the local Mikoshi | To do | |
| X7 | A read-only pass over a Mikoshi behind a private certificate authority, with evidence for each system, since each checks certificates its own way | To do | |
