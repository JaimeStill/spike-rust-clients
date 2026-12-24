# 2026-12-24: what using the approvals and the sub-agents found

`m3-asking-used`: twelve faults that a tester found by using what `m3-approvals` and `m3-agents` built, of rows H9 to H12,
N2 and N3 of [parity](../parity.md). `state` is `mikoshi-state`, `screen` is `mikoshi-screens`, `components` is
`native-components`, `contract` is `native-toolkit`'s, kept on both backends.

| Fault | Cause | What holds it now |
|---|---|---|
| "Always allow" has the focus out of view | The box is brought into view as one part with the words over it, and of a part with no room for all of it the start shows. The box comes whole now, and of the words as much as there is room for | screen `decisions::each_control_comes_into_view_by_tab_on_the_smallest_window` |
| A notice led to an empty part of a card | A session that was left at its end comes back at its end, which is the end of the last call. Whoever comes by a link has the first call from its top; whoever goes Back or Forward has their place | screen `decisions::a_notice_leads_to_the_call_from_its_top_where_the_session_was_left_elsewhere` |
| The chosen sub-agent's status is out of view | The third line of a box of two and a half: the name, the context, then the status. The status comes before the context. The box was also not looked at again as it got lower | screen `agents::the_choice_of_agent_leaves_the_message_to_send_in_view_in_a_low_window`, state `agents::how_a_sub_agent_stands_shows_as_it_changes_and_is_told_once` |
| The next call that waits isn't told | A wait was known by its words, and told where its notice was new. The next call of the same tool has the same words and the same notice. It is known by its calls now | state `decisions::the_next_call_that_waits_is_told_of_where_it_is_called_as_the_one_before` |
| "The calls wait no more…" shows nowhere | It was only told. It is trouble with the decisions as the others are, and stands where they do | state `decisions::decisions_with_no_answer_are_in_doubt_until_the_session_says_and_are_not_sent_again` |
| Trouble with decisions is told twice | The alert that shows it, and the status that tells what happened. The place that shows it tells it; the outbox, which left out what an open dialog says, leaves out this too | screen `decisions::trouble_with_decisions_is_told_once` |
| "This sub-agent has ended…" is told again and again | One live node joined it with how the session stands, so each change of that told all of it. They are three nodes now, and one line to the eye | screen `agents::a_sub_agent_that_has_ended_says_so_over_words_that_stay` |
| Enter in the note does nothing | The note was a field that sends by Enter, with nothing to send | contract `enter_begins_a_line_where_nothing_is_sent`, components `adrift::a_line_that_was_begun_is_no_end_of_the_run`, screen `decisions::enter_in_a_note_begins_a_line_and_sends_nothing` |
| What is off doesn't look off | True of every radio button and check box: only the name changed, by a shade. Mended in the component | components `choice::a_choice_and_a_check_that_are_off_look_off` |
| The note's name is cut at the largest text | A field's name was laid on one line, and so was a choice's, as the captures showed. Both break, and the card has the room | screen `decisions::the_names_on_a_card_show_whole_above_what_they_name_at_the_largest_text` |
| "Try again" says not what | It stands over the conversation, and why is said under it. It is "Read the session again" there | state `chat::a_session_that_cannot_be_read_again_still_shows` |

**Why the test of Tab passed.** It took 60 points of a control as all of it, by the part of it that shows, and its rule had
short words. The largest text gives the rule's words more lines than the window has. It asks by `support::in_view_of` now, with
the longer words of a rule that another one outdoes. Of the other tests that ask whether a control is in view, those of `items`, `tree`,
`settings` and the origin's links were read, and ask for all of it; those of `rules` were left to who works on them. The one on the choice of agent asked where the top of the name
was, and asks for the lines of the words now.

**The idioms.** A note is a `textarea` of a form: `Kind::Lines` is that, beside the field that sends (`Kind::Area`). What it
adds is nothing to HTML's; to our backends, whose fields leave Enter to the program, the toolkit hands an Enter there
as the text of a line break, in the one place that hands a field its events. An Enter that an input method used stays that method's.
An alert is ARIA's `role=alert`: what shows and is live tells itself, so nothing else tells it.

**Left as it is:** the last thing told stays in the accessibility tree, at its end, until the next. On Linux and macOS
AccessKit sends the words with the announcement, but on Windows it raises an event on the node, and the screen reader asks
that for its words afterwards (`accesskit_windows` 0.35.3, `adapter.rs`; read, not tried with a reader). A node that goes at
once could be told as nothing, and for how long it must stay nobody states. A status region on the web keeps its words as
well.

**Not to be known:** that a message to a sub-agent waits with nothing running. The read of a session doesn't say whether an
answer runs. What the tester saw is added to S16 of [improvements](../mikoshi.md).

**Looked at,** in light and dark, by `mise run look -- preview SCREEN`: `chosen`, `doubted`, `asking`, `agents` and
`agent-ended` at 1280, at 390, and at 390 by 500 with the largest text; at the last two sizes also the box and the note as
Tab comes to them; at 390 a box that is off (`strange`);
and `gone` at 1280, at 390, and at 320 with the largest text. No choice that is off as a whole was captured, only tested.

The gate found one more: at 320 with large text the longer name of the button takes two lines, and the row over the
conversation had room for one, so the button was painted over the conversation (preview
`what_was_written_in_a_session_that_is_gone`). The row measures its buttons at its own width now.

What differs from the web, for issue 110: a sub-agent's status stands before its context; the
session's own "Try again" says what it reads.

## What using the mends found

`m3-choosing`: five more, of H10 to H12 and N2.

| Fault | Cause | What holds it now |
|---|---|---|
| Space does nothing on a choice in which nothing is chosen | It had no meaning there. The table of keys in `kit` had it as arrows alone, the contract asks a control's own keys what is due, and the component's test pressed only an arrow, so all three agreed with the fault. Space chooses the option that has the keyboard | components `choice::each_key_of_a_choice_does_what_it_does_in_a_group_of_radio_buttons`, state `kit::every_key_in_every_place_means_one_thing_or_nothing` |
| "Always allow" comes into view without the name of its rule | The rule was named in the words over the box alone. The box has it in its own name now, and the words say only where it goes. The calls that the rule allows are set apart in quotation marks, so that an empty value, or a space at its end, can be told. Where the box is higher than the view, its start shows | screen `decisions::the_box_that_allows_always_names_its_rule_from_the_start_however_long_that_is`, state `decisions::an_approval_for_always_says_which_rule_it_adds_and_where_before_it_can_be_pressed` |
| A key changes a decision that was scrolled out of view | Browsers do so too. Here the focus comes to the control again instead, as by Tab, and a press acts once a frame has drawn it | components `away::a_press_on_what_was_scrolled_away_brings_it_into_view_and_the_next_one_presses_it`, `away::a_key_held_on_what_was_scrolled_away_does_nothing_until_that_is_drawn`, screen `decisions::a_key_changes_no_decision_that_was_scrolled_out_of_view` |
| "The calls wait no more…" reads as if it were of the call over it | It named none. It names the earlier calls on which a choice may have arrived by their tools, and says of the others that what was chosen wasn't sent | state `decisions::the_next_call_that_waits_is_told_of_where_it_is_called_as_the_one_before`, `decisions::what_was_never_sent_is_said_apart_from_what_may_have_arrived` |
| A dismissed notice comes back where a read gives the calls in another order | What was told was compared as a list, and by its words, which have the same order. It is compared by the calls' ids, so a name that is read later brings none back either | state `decisions::a_session_that_waits_for_decisions_is_told_of_once`, `decisions::a_notice_that_was_taken_away_stays_so_as_whose_the_call_is_becomes_known` |

**The review found a second fault that both tables of keys had recorded as intended:** with nothing chosen, Down and Right
chose the first option. In the ARIA Authoring Practices Guide the focus is on the first then, and an arrow goes on from the
focus, so they choose the second. The difference went towards "Approve". Each table was gone through against the guide's
pattern since; the other keys in them agree with it. A group of one with none chosen is in the state's table now.

**Enter on a choice** chooses nothing, as in HTML, where it sends the form. Here it would send the decisions, from a control
that is about one call, so it does nothing.

**The rule for a key out of view** is the toolkit's, `is_unseen`, for every control but a field, which comes into view by
what is typed. It is about keys alone: a click, and a press that an accessibility tool asks for, act at once. It holds where
nothing of the control shows; one of which a part shows is pressed. A press in the same frame as the Tab before it acts. A
press that brings the control back is followed by none in its own frame, however many a slow one holds.
What it adds to the idiom is one press more, where a browser acts unseen. Someone who can't see the window, and whose
screen reader sends the key itself, has that press more as well, and nothing tells them why.

**Not solved:** on the smallest window with the largest text the box alone fills the view, so where the rule goes is only
seen on the way to it.
