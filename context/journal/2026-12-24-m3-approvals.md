# 2026-12-24: the agent asks, and a person answers

`m3-approvals`: rows H6, H12, N2 and N3 of [parity](../parity.md), the first of checkpoint 7.

**The probe.** A real answer on the experiment's own stack was made to ask, and decided on in each wrong way. A decision
that is partial, on a call that is gone, or given twice in one request is refused with 400; one sent again while the answer
goes on, or after it, with 409. The calls wait until the turn that the decisions start is kept, so a lost answer can be
settled by a read. "Always" wrote its rule, and the next call asked again, since `ask` for the whole tool on the same
context decides before it. It is kept as `live_ask::what_the_service_answers_to_decisions`, which runs only when asked for.

**The idiom** is a form: each call a group of radio buttons with nothing chosen, and one button that sends them all. What is
added to it, since an approval acts for a person:

- A choice is held with the call as it was shown, name and arguments included. One that changed or went loses its choice,
  and the person is told. A press on a choice carries the call it was declared for, whole, and the state refuses it on any
  other. That is the page as the press is taken in: a frame may draw a changed call after it.
- What a press sends is what the page had, and the state compares it once more with what is chosen now on the calls that
  wait now. This is what makes a late press harmless, and not a guard by the clock: Jaime's rule that each click acts on what
  is under it stands (2026-12-20). So where calls went while the button was down, it sends what was chosen on those that wait
  still, which can be fewer than were drawn as the press began: the first press does, and a second sends nothing more.
- What a choice opens has its room before anything is chosen, so that nothing comes to lie under a second press. While
  nothing is chosen that room says "Nothing chosen yet."
- As the calls go, the focus goes to the group of them or the conversation, where Enter does nothing; not to the message.

- What "always" adds stands between the choice and its box, so that whoever comes down to the box has passed it. The first
  form had it beneath, where a small window hid it.
- The line by "Send decisions" says what goes out, since the choices themselves can be out of view then: "3 of 3 chosen: 1
  approved, 1 allowed always, 1 denied". Each call is counted once, so that the numbers add up.
- A `target` that is given by its id is said by its path too, over the arguments and never in them, or that this isn't
  known. Items (`item_id`, `item_ids`) are not: the state knows no item's name by its id, so it would take a read for each
  and a list of which tool names its items by which key, and no tool that asks by default takes one.

**Whose a call is** goes by the turns it stands in, and not by its name, which the model makes up: `Thread::asker`. The main
agent's turns always come with the calls; a sub-agent's are read where a call that waits seems to be its own, for a session
that doesn't show too, since its notice says who asks. Until that is known the card says "It can't be told which agent asks",
and "Always allow" is refused with that reason. It asks the turns for the name alone: the service puts a target's id in
the arguments of a call that waits, so these differ from what the turn has.

**A lost answer** is held in one place, `Doubts`, and only the answer that the decisions started moves it on. What was once
sent with no answer keeps a mark of that: if its calls are gone later, the client says that they wait no more and that
whether the person's choices decided them isn't known, and never that their own choice wasn't sent. Nobody is named from
what is only missing: a message of the person's own that interrupts has the service deny every call, so "someone else has
decided" was false there. A context that is gone is said to be deleted, and not by whom. A session that still shows the calls at every look says that
the decisions "don't seem to have arrived", since the looks have no spacing in time.

The choices go only once the service has them. By its source (`Answer.Run` in `domain/chat/answer.go` and `launch` in
`bound.go` at `ce3a365`; read, not tried on the stack), an approved `start_subagent` runs, and its sub-agent begins to work,
before the turn is kept that holds the decisions. So only the main agent going on, or a sub-agent whose own calls were
decided, shows that they are kept. What a new sub-agent does shows nothing.

**What "always" adds is compared again** with what the person was told as they ticked it: whose call it is, the rule in its
words, and what the context is called. Where one of them is otherwise the tick is taken back and the person is told, as
soon as it is known; where it can't be read for now the tick stays and nothing can be sent. The state compares once more as
the decisions go out. A context's new name counts as another, though its id is the same: it is what the person read.

**What a call shows** for a person to decide on: a key that stands twice is said, and adds no rule, since the service reads
none of such arguments; values that aren't words are compacted as it does. What shows nothing goes by Unicode's classes
(`icu_properties`, in the tree already). More than 16 spaces within a line show by how many they are. A space of any width
shows as the common one in the name of a file, a folder or a context, since macOS puts a narrow one in each screenshot's
(the lead's decision); a tool's, an agent's and an argument's name are held to more, and have a mark there
(`hidden::marked` and `hidden::marked_strictly`).

**What a frame costs beside a call of 1 MiB** (26,000 members, the development laptop, in release, at 1280): 73 ms at the
median as it was first built, against the 4 ms that [0002](../../docs/decisions/0002-foundation.md) allows. It is now set out
and laid out once, in pieces of 8 KB of which only those in view are drawn: 0.57 ms at the median and 0.61 ms at most in 95 of 100 frames as
it scrolls on our own backend, 0.73 and 0.80 ms on egui, beside 0.36 and 0.46 ms at the median for short calls. The frame that
lays it out takes 0.16 s and 1.4 s, once, and again at each new width: dragging a window's edge beside such a call stutters,
which nothing here mends.
`contract::stress::*::a_frame_beside_a_huge_call_costs_by_what_shows` in `mikoshi-preview`.

**What must hold, and by what.** Unless said otherwise the tests are `decisions::*` in `mikoshi-state` (state) and
`mikoshi-screens` (screen).

| What | Held by |
|---|---|
| A call shows whole before it can be approved | screen `a_call_shows_whole_and_can_be_read_to_its_end`, `what_a_call_hides_shows_and_what_nobody_knows_is_said`, `each_control_comes_into_view_by_tab_on_the_smallest_window`; `legible::*` in `mikoshi-domain` |
| Whose it is, is what was read | `mikoshi-domain`'s `chat::a_call_that_waits_is_of_the_agent_whose_turns_hold_it`; state `a_call_is_of_the_agent_that_was_read_to_make_it_whatever_its_name_says`, `whose_a_call_is_is_said_once_the_turns_it_is_in_are_read` |
| No press but one meant for it approves | screen `a_press_on_a_choice_chooses_on_no_call_that_took_the_place_of_its_own`, `a_press_that_was_on_its_way_as_the_calls_changed_sends_no_choice_on_another`, `nothing_is_chosen_for_a_person_and_all_goes_out_together_once`, `a_choice_moves_nothing_that_can_be_pressed`, `enter_in_a_note_begins_a_line_and_sends_nothing` |
| What is sent is what was shown | state `what_is_sent_is_what_was_shown_as_it_was_chosen`, `calls_that_took_the_place_of_others_have_nothing_chosen_on_them`, `decisions_on_other_calls_than_those_that_wait_are_refused`, `calls_that_another_client_decided_stop_asking_and_take_their_choices_along` |
| A refusal keeps the draft, a lost answer is a doubt | state `choices_are_kept_until_the_service_has_them`, `decisions_with_no_answer_are_in_doubt_until_the_session_says_and_are_not_sent_again`, `another_answer_says_nothing_of_the_decisions_and_the_doubt_ends_as_the_session_is_read`, `nobody_is_told_that_someone_else_decided_where_their_own_decisions_may_have`, `calls_that_the_person_s_own_message_answered_are_said_to_be_decided_by_nobody`, `what_a_newly_started_sub_agent_does_is_no_sign_that_the_decisions_are_kept`, `a_doubt_about_decisions_stays_while_the_session_cannot_be_read`; screen `a_lost_answer_is_said_beside_the_message_and_sends_nothing_again` |
| "Always" says its rule and context first, and adds no other | state `an_approval_for_always_*`, `an_always_that_would_add_something_else_than_was_said_is_taken_back_and_not_sent`, `an_always_whose_rule_cannot_be_read_now_stays_and_is_not_sent`, `an_approval_is_for_one_call_until_the_person_says_always` (a denial takes it back), `nothing_is_allowed_for_always_where_nobody_can_say_what_that_adds`, `the_rules_are_read_again_as_an_approval_for_always_adds_one`; the words come into view with the box as Tab goes to it, screen `each_control_comes_into_view_by_tab_on_the_smallest_window` |
| A sub-agent's call names it and is led to | screen `a_sub_agent_s_calls_are_led_to_and_name_it`, `the_notice_of_a_sub_agent_s_call_leads_to_its_side_by_keyboard` |

A decision names its call only by the id that the model chose (S12 in [mikoshi](../mikoshi.md)). So a call that is replaced
by another of the same name between the client's last read and the decision's arrival is one this client can't tell apart.

**Older faults mended on the way.** The id of a call was drawn in the ink of what is disabled, which the contract found at
once on a page that shows one. How an answer stands was cut off at the largest text on the narrowest window; it breaks now.

**Differs from the web client:** the calls' heading says "Decision on" its tool; the tool and whose it is stand in the card,
not on its edge; which rule "always" adds, where, and what decides all the same is said before the press, and it can't be
chosen where that isn't known, where the web client names a value alone; the first call comes into view from its top as it
comes; choices stay through a lost answer; characters that hide or turn others are marked; an unknown tool and arguments
that aren't JSON are said to be so; the messages that wait stand in boxes; the web's "started by" and a call's id is left out.

**What stays open.** Choosing an agent (H9 to H11): the choice there was only got its width. Marks for hidden characters in
the list of items, in names of contexts and in matches (issue 159). No approval was pressed by a person or by keys on a real
service: the real one went through the state. Letters that look alike are not told apart, and whose a call is can be
wrong for a moment in a few rare cases (issue 170). A letter typed just as the note under it goes is taken as a key of the page.
