# 2026-12-25: a key for what has just gone

**A key presses the control that a frame has shown to have the focus, or that the person took it to themselves** (N16). Until now it
pressed whatever had the focus as it came. Where a control goes, the focus falls elsewhere, and a key on its way pressed that.

**What the probe found,** by real keys in the screens' tests, with no frame between the change and the key:

| The focus was on | What went | What Enter did |
|---|---|---|
| Stop, with a draft written | The answer ended | **Sent the draft**, from the message field |
| The link to a saved analysis | Another client deleted it | **Saved the answer again**, from the field for a name |
| Pause of an upload | Its file arrived | Cleared the row |
| A notice | The notice | Followed the first one's link |
| Verdict, Always, Decide | The calls | Nothing: the focus falls to the calls or the conversation, which take no press |
| The button or the name in a dialog that deletes, renames or moves | The context | Nothing: the focus falls to the heading |

The cases were chosen by reading where the screens say that the focus falls (`fallbacks`). A control for which they say nothing, and
that falls to its neighbour, was not tried.

- **The mend** is in `native-interaction`, in the one place that already held a press on what was scrolled out of view. The focus knows
  which of its landings a frame has shown. What lands by Tab, a click, a tool or an arrow in a tree is the person's own going, so a
  key at once is for that. What lands by a press isn't: the second Enter within a frame does nothing.
- **What isn't held:** what is typed into a field, an arrow that only moves the focus on, a shortcut, and Escape. Those mean what they
  mean wherever the focus is.
- **It costs** a second press to who opens something by a shortcut and presses Enter within the same frame.
  A slow frame widens that: the time in which an Enter does nothing is as long as the frame takes.
- **egui's own copy of a key** counted as typing, so a second Enter in a frame waited for the next, where the field was seen by then.
  Only letters count for that now.

**Stop is held for longer.** One frame is enough for the rule, and nobody reads in one. Send and Stop are kept apart by a moment
(Jaime), so an Enter for Stop isn't to send the draft a frame later either. The state had the time for it already, a second in which
nothing is sent that a person can't have seen. The screen, which knows where the focus fell from, says so by `Command::HoldDraft`,
and the message's own keys send nothing until then. A state's control knows whether a key or the button asks, since the field and
the button each have their own offer. So the button in Stop's place sends, and those of an unsent message act. Who changes the
draft, was in the field already, or went there themselves sends at once.

**Why an Enter did nothing is told clear of what a person clicks next.** It stood clear of the fields only. Send and Stop stand
beside the field, and it lay over neither, at 320 by 568, 320 by 720, 390 by 720 and 1280 by 720 points, with the usual and the
largest text. It did lie over buttons of an unsent message at each of the three widths, and took the click. It keeps clear of the
composer and of all the messages beside it now, by what kept it clear of fields (`Ui::clear_of_fields`), but not under a dialog,
whose own buttons are where it would go. There was such a place in every window tried, down to 320 by 400 and 568 by 320. Where the
conversation has no room for it, as with the largest text at 320 by 568 and an unsent message, that place is over the header, and
it covers buttons there, such as Notices and Settings, until it goes.

**Beside it, not mended:** a button whose meaning changes under the focus is one control all the same, such as Pause, which becomes
"Try again" as the upload fails. An Enter for the one does the other. Nothing is lost by that one; the others weren't looked for.

| Fault, planted once | The test that sees it |
|---|---|
| Every landing counts as seen | `fallen::a_key_for_what_has_gone_presses_nothing_that_the_focus_fell_to`, `a_key_presses_nothing_that_the_program_sent_the_focus_to_unseen`, `the_second_of_two_presses_in_a_frame_is_not_for_what_the_first_brought`; in `mikoshi-screens` the two `an_enter_for_*` of `uploads` and `keeping`, and two of `notices` |
| Where a person went counts as unseen | `fallen::a_key_presses_what_a_person_went_to_in_that_frame` |
| What is typed is held as well | `fallen::what_is_typed_goes_into_the_field_that_the_focus_fell_to` |
| A second Enter waits for the next frame | The first three of `fallen`, on egui |
| The screen doesn't say that the focus fell | `session::a_key_for_stop_never_sends_the_draft_as_the_answer_ends` |
| The hold is for the buttons too | `session::a_click_within_the_time_that_the_keys_are_held_does_what_it_is_on` |
| Why the Enter did nothing keeps clear of the fields alone | `session::a_click_after_a_refused_enter_reaches_what_it_is_on` |
| Under a dialog it keeps clear of them too | `session::what_is_refused_in_a_dialog_is_told_where_it_is_without_unsent_messages` |
