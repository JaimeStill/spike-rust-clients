# The toolkit layer's trial: steps 1 and 2

Evidence for the conditions in [the toolkit layer](toolkit-layer.md), on egui.

## Step 0: what the independent check found

Each has a test that failed first, on the path the real app takes.

| Fault | Fixed by | Test |
|---|---|---|
| A held key presses a button again and again | A plugin that keeps which keys are down, since winit's repeats reach egui unmarked | `a_held_key_presses_a_button_once` |
| Focus is nowhere after Escape, or after a click on a button, and typing is lost | Escape leaves the focus where it is, and a click on a button doesn't take it | `typing_goes_on_after_escape_and_after_a_button_is_clicked`, `escape_on_a_button_leaves_the_focus_there` |
| A drag that starts on a link shows the keyboard's ring | The ring shows only after Tab | `a_drag_that_starts_on_a_link_shows_no_ring` |
| The 1,500 drags read the highlight only in a window 14,000 high | It is read at the size of the drag, letter by letter, against the tall window | the three `five_hundred_drags_…` |

- **In `look`, with a key really held** for 3 seconds on "Larger": before, the text grew to its largest; after, by one step.
- **The reading fails now for what passed before:** the highlight hidden in windows under 1,000 high (5 of 8 tests
  fail), 14 px short (7 of 8), and painted over (7 of 8). A letter counts as highlighted where the topmost box under it
  is the highlight, at the line's top, middle, and bottom.
