# 2026-12-25: what a click is for

**The second press of a double click does nothing where the first chose an option from a list** (Jaime, issue 210). Until now it
landed on what stood beneath, which may send or delete. It is the second exception to "each click acts on what is under it,
however soon it follows the one before" (N15); the first is a control that stops what it started.

- **The probe:** neither backend hands on a count of clicks. egui has one of its own, and its bridge passes only the presses.
  `Pointer`, in `native-interaction`, counts for both by the time that comes with each frame, and the first exception stands on
  that. So the second does too, and nothing new reads a clock.
- **How others count:** the web's `detail` leaves time and distance to the browser and the system. GTK 4 has 400 ms and 5 pixels by
  default, Windows 500 ms, egui 300 ms and 6 points. Ours are egui's, for the selecting of words too. Whether they should be
  longer is A22 in [questions](../questions.md).
- **"Nothing" is the whole press:** no command, no focus, no drag, and no word selected in a field beneath. A finger that goes on to
  move scrolls all the same
  (`select::a_finger_that_goes_on_after_a_choice_scrolls_what_is_beneath`). The third press is a first one again. An option that was chosen already sends nothing, and guards alike.
- **A fault beside it:** the count goes 1, 2, 3, 1, so where the third press in a row started something, the fourth stopped it, as if
  it were no second press. The first exception asks now whether a press follows another, and not the count.

**A click ends on the control that it began on** (N16), as on the web, where a replaced element is another. The press takes the
generations of the regions around its control with it, and the release asks whether they hold. **An accessibility tool's act** is for what
the tool was told of. Both ask one thing: the generations of the page as it was last shown and told, which
`Interaction` keeps. What isn't of those, nobody has seen or heard of, and a press on it is for nothing as well.

- **What the platforms do** (read in the sources of accesskit_atspi_common 0.21.2, accesskit_windows 0.35.3 and accesskit_macos
  0.27.3, not tried): an act on a node that isn't in the adapter's tree is refused or left out. But the request goes
  through the event loop, so a frame may be shown between the two, and the adapter knows no generations. Our own refusal is by the
  nodes of the last telling, and by the generations.
- **What stays open:** a request that was under way while a frame told of another control by the same name, in no region with a
  generation. And a list's row that went and came back, since only the list knows which rows it told of.

**A click on a notice can be lost by this:** the notices are named by their places, and so are all new ones whenever any of them
comes, goes or changes its words. A click during which that happens does nothing, though its own notice stays. Before, it could
dismiss the one that had come into its place. This ends once each notice is named by itself, which is the next slice.
The press itself changes no notice, or every such click would be lost. That was tried: with a check around all that the screen does
as the focus lands somewhere, that no notice changed by it, the 766 tests of the screens and the preview passed, which press
each control of each state. A field that is left while the button is down says nothing until it is up (`Filling`). The one that acts at
once is the page's number: `items::the_click_that_leaves_a_typed_page_dismisses_the_notice_it_is_on`.

**Limits:** the time is the frame's. Two presses that a slow frame holds up come at one time and count as a double click; and a second
press that comes in the frame after a slow one may count as too late.

Each fault was planted once, and each was seen on both backends:

| Fault | The test in `native-components` that sees it |
|---|---|
| The second press acts | `select::the_second_press_of_a_double_click_on_an_option_does_nothing`, `a_double_click_on_an_option_over_a_field_leaves_that_alone` |
| So does the third do nothing | The first of those |
| A slower click does nothing; or a key's choice guards too | `select::a_click_after_a_choice_acts_unless_it_is_the_second_of_a_double_click` |
| The fourth press in a row goes by the count | `rows::the_press_after_the_third_in_a_row_is_guarded_as_any_is` |
| A release asks for no generation | `same::a_click_ends_on_the_control_that_it_began_on` |
| A press asks for none | `same::a_press_on_what_has_gone_is_not_for_what_nobody_was_shown` |
| A tool's act asks for none; or not whether the node was told | `same::a_tool_acts_on_what_it_was_told_of`; the second also `decisions::a_choice_that_comes_back_as_the_other_of_its_name_goes_is_seen_before_it_can_be_sent` in `mikoshi-screens`, which asks a tool too for a Send that isn't told |
| The swallowed press isn't aimed at what scrolls beneath | `select::a_finger_that_goes_on_after_a_choice_scrolls_what_is_beneath` |

The contract holds each select of a page to a double click on its options. With the first fault, four of the client's pages
fail there, those of the filters (`contract::page::*` in `mikoshi-preview`): a double click on an option also added a filter, or
turned the one beneath on or off.
