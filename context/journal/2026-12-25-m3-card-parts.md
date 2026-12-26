# 2026-12-25: lines in the middle, and a button of any kind with an icon

Two parts that the card of a file which can only be saved needs (I5), beneath the screens. The card itself is built elsewhere.

## A text's lines can stand in the middle

`native_surface::Job` has an `align`: CSS's `text-align`, of which there are `Start` and `Center`, since nobody needs more yet. Each
line stands in the middle of the **widest line**, and not of the room that the text was broken for. So a text is as wide as it was,
one that was laid out in more room can be used again, and whoever has more room than the text says where it stands in that. For a
declared layout that is `Places::words`, which puts such a text in the middle of a wider place.

What rests on where a line begins, asked before anything was built:

| Reads it from the laid text (`Line::stops`), and follows | Takes the left edge, or the text's width |
|---|---|
| a selection's boxes, and which letter a press is on (the transcript) | `Places::words`: mended |
| the boxes behind marks and behind code; a link's place and its focus in running text | the `link` component alone on its line, which paints its words at its place's corner |
| the end of a line that is cut, and of a name that a list marks as gone | a line that is `cut`: one line, so whoever places it centers it by its width |
| the mark of what is under way in a title | a table's centered column, which moves the whole cell |

**The caret** is in neither. It stands in a field, and a field's text is no `Job`: its `is_centered`, by now `is_short`, is its own.

- In egui the rows are moved by whole pixels, since the letters were drawn for those. A line may so be up to half a pixel off.
- Parley centers in the room that it broke for. The headless backend breaks a second time, for the widest line.
- The spaces that hang past a line's end don't count. Those before a line break of the text's own do, in both.

`lines_stand_in_the_middle` keeps it on both backends: the same breaks, width and letters as from the start, and as much room before
each line as after it, for every text that the breaking of lines is kept with. A capture shows the boxes that
`Line::spread` gives for a range, and a link's rule. No transcript centers a text yet, so that its selection follows was read, not tried.

## What a button shows is apart from how it is filled

`Content` (an icon, words, a key) is what a button shows, and `Kind` its fill, edge and ink. One `Row` lays the content out and paints
it, and one `show` fills the button, for `button`, `button_saying`, `glyph_button` and `mark_button` alike. `danger_button` and its size
are gone: that is `Kind::Danger` with an icon. No function was added; `button_saying` and `label_size` take content where they took words.

## Evidence

| Planted fault | Seen by |
|---|---|
| The headless backend centers nothing | `lines_stand_in_the_middle` there, and not on egui |
| egui's rows aren't moved | the same on egui, and not on headless |
| `Places::words` leaves such a text at its place's corner | `a_text_with_its_lines_in_the_middle_stands_in_the_middle_of_a_wider_place` |
| No gap after an icon | `every_kind_shows_an_icon_words_and_a_key_in_a_row`, on both backends |
| A danger button's words in the color of its fill | that, and `a_button_with_an_icon_keeps_the_contract`, on both |

`look:places` against `87621d14` first found the words of the button that deletes up to 0.72 of a unit to the side of where they
were, which is a pixel at 1280, since the row was centered to a fraction. An icon now stands on a whole pixel and the words follow it, as
they did in `danger_button`. Before that mend 560 of 600 windows of twelve screens were the same, and the 40 others were all the delete
dialog's. After it, all 300 of six screens are (main, delete, upload, uploads, settings, unshown).

Captures, in the worktree's `.state/shots/`: `parts/parts/` and `parts/parts-large/` (a throwaway page of both parts, 390 and 800, both
themes, the second at the largest text), and `preview/card-parts-delete/`.

## Left as it was

Each would change a screen that exists, so none was done here:

- A name that breaks inside a button begins its lines at the left. CSS centers them in a button.
- A table's centered column moves a cell whose text breaks as one block. The web centers each line; `Job::align` would now do it.
- The gap between an icon and words is `space.xs3`, as the button that deletes has it. The drawing of the card had `space.xs2`.
- The catalog has no icon yet for a file, a video, a download, a link outside or play (`native-design/tools/glyphs.py`).
