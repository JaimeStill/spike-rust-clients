# 2026-12-29 · What a key brings into view has just come (M4)

An Approve that is out of view has often stood in the page for long. Tab brought it into view, and Enter one frame later sent it: the person had about 16 ms to read what for. Found by the question
where else a focus that has just come is let through ([one owner](2026-12-29-m4-one-owner.md)).

- **What comes into view by a key begins its half second then:** by Tab, by a page's key, by End or Home, and by an arrow that scrolls. They jump, and nobody watches it come. The keys that scroll
  counted as the wheel does until now.
- **What was in view already keeps its time** as the view jumps, for it stood still in the page. So Tab and Enter right after each other still press what a person sees.
- **The person's own scrolling stays as it was:** by the wheel, a finger or the bar they watch it come, and aim at it by that. A press beside the bar's handle jumps too, and stays with the bar.
- **`Standing` decides it,** which owns what came into view. A list only says that it jumped (`Room::jumped`), and by how much the person moved it, by which what stood still is known.
- **A test said otherwise for keys:** `a_press_right_after_scrolling_to_a_choice_is_for_it` had an arrow's lines count as the wheel. It holds that by the wheel and the bar now, and for keys that a press counts
  after the half second.
- **The button shows that it isn't ready** in that half second, as at any other time, since its look and the next press have one answer. A screen reader's own press waits for no half second (A28), so it is
  told of no button that does nothing.

**The property is stricter in two places** that the review of the change before found: a key that comes right after the program sent the focus to the button is held to sending nothing, and a click in the
same frame no longer excuses a key that sent what was out of view.

**What this leaves:** a view that is too low to show half of a button never counts as having revealed it, so Tab, and Enter one frame later, still press there. That is a view of some 30 points at the most.

## Evidence

| What | How it was seen |
|---|---|
| By Tab, by Enter where the focus is, and with a frame between | `what_a_key_goes_to_out_of_view_is_pressed_once_it_has_stood_in_view`. It fails where a list doesn't say that Tab made it jump |
| By Page Down, End, and an arrow | `what_a_key_scrolls_into_view_has_just_come`. It fails where a list doesn't say so of keys |
| By values, in any order | `what_jumps_into_view_begins_its_half_second_then` and the property. Both fail where a jump counts as scrolling, and where a jump begins the half second of what was in view |
| A key after the program's focus | The property fails (seed 427) where what the program sends the focus to counts as known |
