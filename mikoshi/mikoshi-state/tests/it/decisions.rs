//! The calls that wait for a person: what they choose, what is sent of it, and what becomes of that.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::time::Duration;

use crate::support::Frame;
use crate::support::chat::{
    agent, ask_of, calls, chat_path, committed, ended, happened, hear, here, message, number,
    parse, paused, plain, posts, text, the_events, took, waiting,
};
use crate::support::states::run;
use crate::support::{PSYOPS, ROOT, SHARE, TAPES, TOUR, World, context, held, refusal, silence};
use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::chat::{Decided, Decision, Pending};
use mikoshi_domain::events::{self, Happening, Put};
use mikoshi_domain::id::{ContextId, InteractionId};
use mikoshi_domain::rules::{Effect, NewRule, TARGET};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::chat::{asked, called, launched, numbered, pending, returned, turn};
use mikoshi_state::always::{Called, Reach};
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Choice, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::decisions::{Again, Chosen};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::request::{Answer, Calls, Heard, Listen, Request, Source, Trouble, Wait};
use mikoshi_state::state::{Start, State};
use mikoshi_state::tree::TreeId;

/// What a press on Approve, or on Deny, does on a call as it waits now.
fn press(state: &State, call: InteractionId, approves: bool) -> Result<Command, Refusal> {
    state.decides(waiting(), &now(state, call), approves)
}

/// Decides on it.
fn decide(state: &mut State, call: InteractionId, approves: bool) {
    let press = press(state, call, approves).unwrap();
    run(state, [press]);
}

/// Approves the main agent's call, and says what approving the sub-agent's does then: it sends both.
fn last(state: &mut State) -> Command {
    let [main, side] = calls();
    decide(state, main, true);
    let last = press(state, side, true).unwrap();
    assert!(matches!(last, Command::Decide(..)), "{last:?}");
    last
}

/// The decisions that a press sends.
fn all_of(press: &Command) -> Vec<Decided> {
    match press {
        Command::Decide(.., all) => all.clone(),
        other => panic!("{other:?}"),
    }
}

/// A call as it waits now.
fn now(state: &State, call: InteractionId) -> Pending {
    let chat = state.shown_chat().unwrap();
    chat.waits_with(call).unwrap().clone()
}

/// Both calls are approved, and that is sent.
fn sent(world: &World) -> (State, Command) {
    let mut state = world.open(&chat_path(waiting()));
    let send = last(&mut state);
    world.run(&mut state, send.clone());
    state.told();
    (state, send)
}

/// Both were approved and not taken: the one whose press sent them is asked again.
const ASKED_AGAIN: [Option<bool>; 2] = [Some(true), None];

fn chosen(state: &State, call: InteractionId) -> Chosen {
    let chat = state.shown_chat().unwrap();
    chat.chosen(number(state, call))
}

fn approved(state: &State) -> [Option<bool>; 2] {
    let chat = state.shown_chat().unwrap();
    calls().map(|call| chat.chosen(number(state, call)).approves)
}

#[test]
fn decisions_go_out_together_once_every_call_is_chosen() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let at = |call: fn(CallNumber) -> InView, state: &State, of| {
        let control = state.control(&Focus::View(call(number(state, of))));
        control.unwrap()
    };
    let label = |state: &State, of| at(InView::Approve, state, of).label;
    let choose = |call, choice| Command::Choose(waiting(), ask_of(call), choice);
    // What belongs to a decision comes before it, and nothing is sent by the first of two.
    run(&mut state, [choose(main, Choice::Always(true))]);
    assert_eq!(label(&state, main), "Approve this one");
    let first = at(InView::Approve, &state, main).kind.click().cloned();
    assert_eq!(first, Some(Ok(choose(main, Choice::Approve))));
    run(&mut state, [first.unwrap().unwrap()]);
    let some = Refusal::Unfinished("1 of 2 chosen".to_owned());
    assert_eq!(state.shown_chat().unwrap().decisions(), Err(some));
    assert_eq!(posts(&state), []);
    let undecided = state.control(&Focus::View(InView::Undecided)).unwrap();
    assert_eq!(
        undecided.label,
        "Sub-agent \u{201c}Survey\u{201d} still waits for your choices"
    );
    let Some(Ok(to)) = undecided.kind.click().cloned() else {
        panic!("{undecided:?}");
    };
    world.run(&mut state, to);
    assert_eq!(label(&state, side), "Approve and send all");
    let noted = number(&state, side);
    run(
        &mut state,
        [
            Command::AddNote(noted),
            Command::Write(Field::Note(noted), "not now".into()),
        ],
    );
    let deny = at(InView::Deny, &state, side);
    assert_eq!(deny.label, "Deny and send all");
    let last = deny.kind.click().cloned().unwrap().unwrap();
    let decided = all_of(&last);
    let given: Vec<_> = decided
        .iter()
        .map(|it| (it.call.as_str(), it.decision.clone()))
        .collect();
    let note = "not now".to_owned();
    assert_eq!(
        given,
        [
            ("call-6", Decision::Approve { always: true }),
            ("call-5/c1", Decision::Deny { note }),
        ]
    );
    let half = Command::Decide(waiting(), ask_of(side), false, decided[..1].to_vec());
    assert_eq!(state.check(&half), Err(Refusal::ChoicesChanged));
    // Whoever pressed to keep a choice sends nothing by it, though it is the last by now.
    let kept = choose(side, Choice::Deny);
    assert_eq!(state.check(&kept), Err(Refusal::ChoicesChanged));
    world.run(&mut state, last);
    assert_eq!(
        state.check(&choose(main, Choice::Deny)),
        Err(Refusal::Sending)
    );
    let post = posts(&state).remove(0);
    assert!(matches!(post.source, Source::Decisions(..)));
    hear(&mut state, &post, [Heard::Started]);
    assert_eq!(state.standing(waiting()), Standing::Answering);
    assert!(state.notices().is_empty());
}

/// A person decides on a call where they can read what led to it.
#[test]
fn a_call_is_decided_on_at_the_side_of_the_agent_that_made_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let offered = |state: &State| {
        let on = |call| Focus::View(InView::Approve(call));
        calls().map(|call| state.control(&on(number(state, call))).is_some())
    };
    assert_eq!(offered(&state), [true, false]);
    decide(&mut state, calls()[0], true);
    let to_side = state.control(&Focus::View(InView::Undecided)).unwrap();
    world.run(&mut state, to_side.kind.click().cloned().unwrap().unwrap());
    assert_eq!(offered(&state), [false, true]);
}

#[test]
fn an_approval_is_for_one_call_until_the_person_says_always() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let approve = |always| Decision::Approve { always };
    let deny = || Decision::Deny {
        note: String::new(),
    };
    decide(&mut state, side, true);
    // What the press on Approve, or on Deny, sends then.
    for (always, approves, expected) in [
        (None, true, approve(false)),
        (Some(true), true, approve(true)),
        (Some(false), true, approve(false)),
        (Some(true), false, deny()),
        (None, true, approve(true)),
    ] {
        run(
            &mut state,
            always.map(|it| Command::Choose(waiting(), ask_of(main), Choice::Always(it))),
        );
        let sent = all_of(&press(&state, main, approves).unwrap());
        let sent: Vec<_> = sent.into_iter().map(|it| it.decision).collect();
        assert_eq!(sent, [expected, approve(false)], "{always:?}, {approves}");
    }
}

/// A denial takes always back, so an approval after it is for one call again.
#[test]
fn a_denial_takes_always_back() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, _] = calls();
    let always = Command::Choose(waiting(), ask_of(main), Choice::Always(true));
    run(&mut state, [always]);
    for approves in [true, false, true] {
        decide(&mut state, main, approves);
        let now = chosen(&state, main);
        assert_eq!(now.approves, Some(approves));
    }
    assert!(!chosen(&state, main).always);
}

/// What approving a call for always adds, in words.
fn adds(state: &State, call: InteractionId) -> String {
    state.allows(number(state, call)).unwrap().to_string()
}

#[test]
fn an_approval_for_always_says_which_rule_it_adds_and_where_before_it_can_be_pressed() {
    let world = World::new();
    let mut state = State::new(Start {
        location: Location::read(&chat_path(waiting())),
        ..Start::in_zone(Zone::UTC)
    });
    let is_rules = |it: &Request| matches!(it, Request::Rules(_));
    state.settle_with(|it| world.answer(it).filter(|_| !is_rules(it)));
    let [main, side] = calls();
    let always = Command::Choose(waiting(), ask_of(main), Choice::Always(true));
    let reading = "Reading which rule that adds\u{2026}";
    assert_eq!(adds(&state, main), reading);
    assert_eq!(
        state.check(&always),
        Err(Refusal::Unfinished(reading.to_owned()))
    );
    world.settle(&mut state);
    assert_eq!(
        adds(&state, main),
        "Adds a rule to share/psyops and everything below it."
    );
    assert_eq!(
        adds(&state, side),
        "Adds a rule to tour and everything below it.",
        "it goes on what the sub-agent works over"
    );
    assert_eq!(state.check(&always), Ok(()));
    let label = |state: &State, call| {
        let always = state.control(&Focus::View(InView::Always(number(state, call))));
        always.unwrap().label
    };
    // The box names the rule, so that whoever ticks it has that before them.
    assert_eq!(
        label(&state, main),
        "Always allow \u{201c}start_subagent when target is share\u{201d}"
    );
    let side_path = format!("{}?agent={}", chat_path(waiting()), paused());
    world.run(&mut state, Command::Open(Location::read(&side_path)));
    assert_eq!(label(&state, side), "Always allow \u{201c}list\u{201d}");
    // What is empty, or ends in a space, can be told.
    for (value, said) in [("", ""), ("share ", "share ")] {
        let arguments = format!(r#"{{"target":"{value}"}}"#);
        world.keeps(waiting(), |held| {
            held.pending[0] = pending(&numbered(31), "call-6", "start_subagent", &arguments);
        });
        let state = world.open(&chat_path(waiting()));
        let rule = format!("Always allow \u{201c}start_subagent when target is {said}\u{201d}");
        assert_eq!(label(&state, main), rule);
    }
}

#[test]
fn an_approval_for_always_says_what_decides_all_the_same() {
    let world = World::new();
    let ask = |tool: &str| NewRule {
        tool: tool.to_owned(),
        only: None,
        effect: Effect::Ask,
    };
    let share_only = NewRule {
        only: Some((TARGET.to_owned(), vec![context(SHARE).to_string()])),
        ..ask("start_subagent")
    };
    world
        .chats
        .borrow_mut()
        .add_rule(context(TOUR), &ask("list"));
    world
        .chats
        .borrow_mut()
        .add_rule(context(PSYOPS), &share_only);
    let state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let said = adds(&state, side);
    assert!(
        said.ends_with(" It changes nothing while \u{201c}ask list\u{201d} is there."),
        "{said}"
    );
    let said = adds(&state, main);
    let own = "while \u{201c}ask start_subagent when target is share\u{201d} is there.";
    assert!(said.ends_with(own), "{said}");
}

#[test]
fn nothing_is_allowed_for_always_where_nobody_can_say_what_that_adds() {
    let world = World::new();
    let [main, side] = calls();
    let id = numbered(31);
    let refused = |world: &World, said: &str| {
        let state = world.open(&chat_path(waiting()));
        let ask = now(&state, main);
        let choose = |choice| Command::Choose(waiting(), ask.clone(), choice);
        assert_eq!(adds(&state, main), said);
        let always = choose(Choice::Always(true));
        let why = Err(Refusal::Unfinished(said.to_owned()));
        assert_eq!(state.check(&always), why);
        state
    };
    let puts = |call: String| {
        world.keeps(waiting(), |held| held.pending[0] = call);
    };
    puts(pending(&id, "call-6", "ghost\u{202E}buster", "{}"));
    let said = "The service lists no tool called ghost\u{FFFD}buster, so what a rule would allow isn't known.";
    let state = refused(&world, said);
    let ask = state.shown_chat().unwrap().asks(None)[0].clone();
    assert_eq!(state.lists_tool(&ask), Some(false));
    puts(pending(&id, "call-6", "start_subagent", "{}"));
    let said = "The call has no target, which a rule on it goes by.";
    let state = refused(&world, said);
    let ask = state.shown_chat().unwrap().asks(None)[0].clone();
    assert_eq!(state.lists_tool(&ask), Some(true));
    let twice = format!(r#"{{"target":"{0}","target":"{0}"}}"#, context(TOUR));
    puts(pending(&id, "call-6", "start_subagent", &twice));
    let said =
        "\u{201c}target\u{201d} stands twice in the call, so the service adds no rule for it.";
    refused(&world, said);
    // One whose sub-agent can't be read is decided beside the main agent's, and isn't called the main agent's.
    world.keeps(waiting(), |held| held.children.clear());
    let state = world.open(&chat_path(waiting()));
    let shown = state.shown_chat().unwrap();
    let ask = shown.asks(None).into_iter().find(|it| it.id == side);
    let ask = ask.unwrap();
    assert_eq!(state.whose(ask).as_deref(), Some(UNTOLD));
    assert_eq!(
        adds(&state, side),
        "It can't be told which agent asks, so where a rule would go isn't known."
    );
}

/// Whether a call's tool is known is said over its buttons: coming later, it would move them.
#[test]
fn who_comes_back_to_a_call_finds_at_once_whether_its_tool_is_listed() {
    let world = World::new();
    world.keeps(waiting(), |held| {
        held.pending[0] = pending(&numbered(31), "call-6", "ghost", "{}");
    });
    let mut state = world.open(&chat_path(waiting()));
    let lists = |state: &State| {
        let ask = state.shown_chat().unwrap().asks(None)[0].clone();
        state.lists_tool(&ask)
    };
    assert_eq!(lists(&state), Some(false));
    world.run(
        &mut state,
        Command::Open(Location::read(&chat_path(plain()))),
    );
    let back = Command::Open(Location::read(&chat_path(waiting())));
    assert_eq!(state.run(back), Ok(()));
    let are_rules = |it: &Request| matches!(it, Request::Rules(_));
    state.settle_with(|it| world.answer(it).filter(|_| !are_rules(it)));
    assert!(state.waits_for().iter().any(|it| are_rules(&it.request)));
    assert_eq!(lists(&state), Some(false), "while the rules are read");
}

#[test]
fn the_rules_are_read_again_as_an_approval_for_always_adds_one() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let events = the_events(&state);
    let decided = |rules| {
        happened(Happening::Decided {
            session: plain(),
            rules,
        })
    };
    let reads = |state: &State| {
        let waits = state.waits_for().into_iter().map(|it| it.request);
        let rules = waits.filter_map(|it| match it {
            Request::Rules(on) => Some(on),
            _ => None,
        });
        rules.collect::<Vec<_>>()
    };
    state.hear(&events, decided(Vec::new()));
    assert_eq!(reads(&state), []);
    let id = numbered(9).parse().unwrap();
    state.hear(&events, decided(vec![id]));
    let mut both = [context(PSYOPS), context(TOUR)];
    both.sort_unstable();
    assert_eq!(
        reads(&state),
        both,
        "what an approval would add is told by them"
    );
    world.settle(&mut state);
    let mut state = world.open(&format!("/contexts/{}", context(PSYOPS)));
    let events = the_events(&state);
    world.run(&mut state, Command::Begin(Task::EditRules));
    state.hear(&events, decided(vec![id]));
    assert_eq!(reads(&state), [context(PSYOPS)], "of the open dialog");
}

#[test]
fn decisions_on_other_calls_than_those_that_wait_are_refused() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let last = last(&mut state);
    let all = all_of(&last);
    let check = |state: &State, decided: &[&Decided]| {
        let decided = decided.iter().copied().cloned().collect();
        state.check(&Command::Decide(
            waiting(),
            ask_of(calls()[1]),
            true,
            decided,
        ))
    };
    let [main, side] = &all[..] else {
        panic!("{all:?}");
    };
    let other = Decided {
        ask: main.ask,
        call: parse("\"call-9\""),
        decision: main.decision.clone(),
    };
    // By the same name as one that waits, and another ask.
    let later = Decided {
        ask: main.ask,
        ..side.clone()
    };
    for wrong in [
        &[][..],
        &[main],
        &[side],
        &[main, main],
        &[main, &other],
        &[main, &later],
        &[main, side, &other],
        &[main, side, side],
    ] {
        let checked = check(&state, wrong);
        assert_eq!(checked, Err(Refusal::ChoicesChanged), "{wrong:?}");
    }
    let idle = world.open(&chat_path(plain()));
    let nothing = Command::Decide(plain(), ask_of(calls()[1]), true, Vec::new());
    assert_eq!(idle.check(&nothing), Err(Refusal::NotThere));
    assert_eq!(check(&state, &[side, main]), Ok(()), "in any order");
    world.run(&mut state, last);
    assert_eq!(check(&state, &[main, side]), Err(Refusal::Sending));
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    assert_eq!(check(&state, &[main, side]), Err(Refusal::Sending));
}

#[test]
fn calls_that_another_client_decided_stop_asking_and_take_their_choices_along() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let send = last(&mut state);
    world.run(&mut state, send);
    let refused = number(&state, main);
    let post = posts(&state).remove(0);
    let conflict = Trouble::Failed(refusal(
        409,
        "the session holds no call awaiting a decision",
    ));
    hear(&mut state, &post, [Heard::Refused(conflict)]);
    let chat = state.shown_chat().unwrap();
    assert_eq!(
        chat.chosen(refused).approves,
        Some(true),
        "kept until it is known"
    );
    assert_eq!(
        state.trouble_of_decisions(waiting()).unwrap().to_string(),
        "T: the session holds no call awaiting a decision."
    );
    world.keeps(waiting(), |held| drop(held.pending.remove(0)));
    world.settle(&mut state);
    let chat = state.shown_chat().unwrap();
    assert_eq!(chat.chosen(refused).approves, None);
    let own = chat.chosen(number(&state, side));
    assert_eq!((own.approves, own.again), (None, Some(Again::NotSent)));
    let told = format!("{WENT}.");
    let shown = state.trouble_of_decisions(waiting()).unwrap();
    assert_eq!(shown.of_decisions(), told);
    let gone = state.control(&Focus::View(InView::Approve(refused)));
    assert_eq!(gone, None);
    let send = press(&state, side, true).unwrap();
    assert_eq!(all_of(&send).len(), 1);
}

/// Whose a call is may be read late. That changes what the notice says where it is there, and brings none back.
#[test]
fn a_notice_that_was_taken_away_stays_so_as_whose_the_call_is_becomes_known() {
    for is_dismissed in [false, true] {
        let world = World::new();
        world.keeps(waiting(), |held| drop(held.pending.remove(0)));
        let mut state = State::new(Start {
            location: Location::read(&chat_path(waiting())),
            ..Start::in_zone(Zone::UTC)
        });
        state.settle_with(|it| match it {
            Request::Subagent(..) => Some(it.failed(silence())),
            _ => world.answer(it),
        });
        let key = NoticeKey::Waits(waiting());
        let said = |state: &State| state.notices().get(&key).map(|it| it.text.clone());
        assert!(said(&state).unwrap().contains("which agent isn't known"));
        if is_dismissed {
            run(&mut state, [Command::Dismiss(key.clone())]);
        }
        state.told();
        let side = format!("{}?agent={}", chat_path(waiting()), paused());
        world.run(&mut state, Command::Open(Location::read(&side)));
        world.run(&mut state, Command::Reload);
        let whose = state.whose(&now(&state, calls()[1]));
        assert_eq!(whose.unwrap(), "Sub-agent \u{201c}Survey\u{201d}");
        let now = said(&state);
        assert_eq!(now.is_none(), is_dismissed, "{now:?}");
        assert!(now.is_none_or(|it| it.contains("Survey")));
        assert_eq!(state.told(), [""; 0], "it is the same call");
    }
}

#[test]
fn a_session_that_waits_for_decisions_is_told_of_once() {
    let world = World::new();
    let start = Start {
        location: Location::read(&chat_path(waiting())),
        ..Start::in_zone(Zone::UTC)
    };
    let (mut state, told) = world.open_telling(start);
    let said = "2 calls wait for decisions: start_subagent (main agent), list (sub-agent \u{201c}Survey\u{201d}), in \
                \u{201c}Hello?\u{201d}";
    assert_eq!(told, [said]);
    let key = NoticeKey::Waits(waiting());
    assert_eq!(state.notices().get(&key).unwrap().text, said);
    let path = state.notices().get(&key).unwrap().to.to_string();
    assert_eq!(path, chat_path(waiting()));
    world.run(&mut state, Command::Reload);
    assert_eq!(state.told(), [""; 0]);
    world.run(&mut state, Command::Dismiss(key.clone()));
    world.run(&mut state, Command::Reload);
    assert!(state.notices().is_empty(), "it was taken away");
    // The service promises no order of them.
    world.keeps(waiting(), |held| held.pending.reverse());
    world.run(&mut state, Command::Reload);
    assert!(state.notices().is_empty(), "they are the same calls");
    assert_eq!(state.told(), [""; 0]);
    world.keeps(waiting(), |held| held.pending.reverse());
    world.keeps(waiting(), |held| drop(held.pending.remove(0)));
    world.run(&mut state, Command::Reload);
    let notice = state.notices().get(&key).unwrap();
    assert_eq!(
        notice.text,
        "list (sub-agent \u{201c}Survey\u{201d}) waits for a decision, in \u{201c}Hello?\u{201d}"
    );
    let side = format!("{}?agent={}", chat_path(waiting()), paused());
    assert_eq!(notice.to.to_string(), side);
    world.keeps(waiting(), |held| held.pending.clear());
    world.run(&mut state, Command::Reload);
    assert!(state.notices().is_empty());
}

/// The next call is told of as the first was, also where the same agent asks for the same tool, whether the choice on the
/// one before arrived or nobody knows, and where the notice of that is there still or was taken away.
#[test]
fn the_next_call_that_waits_is_told_of_where_it_is_called_as_the_one_before() {
    for (is_known, is_dismissed) in [(true, false), (true, true), (false, false), (false, true)] {
        let world = World::new();
        let call = |number| pending(&numbered(number), &format!("c{number}"), "extract", "{}");
        world.keeps(waiting(), |held| {
            let own = [41, 42].map(|it| called(&format!("c{it}"), "extract", "{}"));
            held.turns.push(turn(9, &own));
            held.pending = vec![call(41)];
        });
        let mut state = world.open(&chat_path(waiting()));
        let first = numbered(41).parse().unwrap();
        let send = press(&state, first, true).unwrap();
        world.run(&mut state, send);
        if is_dismissed {
            let key = NoticeKey::Waits(waiting());
            run(&mut state, [Command::Dismiss(key)]);
        }
        state.told();
        world.keeps(waiting(), |held| held.pending = vec![call(42)]);
        let post = posts(&state).remove(0);
        if is_known {
            let answer = [
                Heard::Started,
                committed(),
                ended(Ending::Asks(vec![Ok(parse(&call(42)))])),
            ];
            hear(&mut state, &post, answer);
        } else {
            hear(&mut state, &post, [Heard::Refused(Trouble::Died)]);
        }
        world.settle(&mut state);
        let told = state.told();
        if !is_known {
            // It stands right under the call that waits now, which is one of the same tool.
            let trouble = state.trouble_of_decisions(waiting()).unwrap();
            assert_eq!(
                trouble.of_decisions(),
                "The earlier call of extract waits no more. Whether your choice decided it isn't known."
            );
        }
        let waits = "extract (main agent) waits for a decision, in \u{201c}Hello?\u{201d}";
        let count = told.iter().filter(|it| *it == waits).count();
        assert_eq!(count, 1, "{is_known}, {is_dismissed}: {told:?}");
        let key = NoticeKey::Waits(waiting());
        assert_eq!(state.notices().get(&key).unwrap().text, waits);
        world.run(&mut state, Command::Reload);
        assert_eq!(state.told(), [""; 0], "a read says the same");
    }
}

#[test]
fn what_is_sent_is_what_was_shown_as_it_was_chosen() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, _] = calls();
    let old = last(&mut state);
    decide(&mut state, main, false);
    assert_eq!(state.check(&old), Err(Refusal::ChoicesChanged));
    decide(&mut state, main, true);
    assert_eq!(state.check(&old), Ok(()));
    // The same ask comes back as another call.
    let other = pending(&numbered(31), "call-6", "start_subagent", "{}");
    world.keeps(waiting(), |held| held.pending[0] = other);
    world.run(&mut state, Command::Reload);
    let told = "A call you had chosen on has changed since. Nothing was sent. Look at it again, in \
                \u{201c}Hello?\u{201d}.";
    // It waits as one that wasn't told of yet, though its id was.
    let waits = "2 calls wait for decisions: start_subagent (main agent), list (sub-agent \u{201c}Survey\u{201d}), \
                 in \u{201c}Hello?\u{201d}";
    assert_eq!(state.told(), [told, waits]);
    assert_eq!(approved(&state), [None, None]);
    let some = Refusal::Unfinished("1 of 2 chosen".to_owned());
    assert_eq!(state.check(&old), Err(some));
    // A press on what showed before isn't on what waits now, though the ask is the same.
    for choice in [Choice::Approve, Choice::Deny] {
        let before = Command::Choose(waiting(), ask_of(main), choice);
        assert_eq!(state.check(&before), Err(Refusal::ChoicesChanged));
    }
    let anew = last(&mut state);
    assert_eq!(
        anew, old,
        "by the name of the call, which is all the service takes"
    );
}

/// What is pressed belongs to the call that was seen, so what differs in anything is another, and what is read again as it
/// was is not.
#[test]
fn a_call_that_differs_in_anything_has_a_number_that_none_had() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let of = |call: &str, name: &str, given: &str| pending(&numbered(31), call, name, given);
    let own = [of("call-6", "list", "{}"), of("call-7", "list", "{}")];
    let mut read = |calls: &[&String]| {
        world.keeps(waiting(), |held| {
            held.pending = calls.iter().map(|it| (*it).clone()).collect();
        });
        world.run(&mut state, Command::Reload);
        let chat = state.shown_chat().unwrap();
        let numbers = chat
            .asks(None)
            .into_iter()
            .map(|it| chat.number(it).unwrap());
        numbers.collect::<Vec<_>>()
    };
    let first = read(&[&own[0]]);
    assert_eq!(read(&[&own[0]]), first, "read again");
    let mut had = first.clone();
    for other in [
        of("call-8", "list", "{}"),
        of("call-6", "extract", "{}"),
        of("call-6", "list", "{ }"),
        // It was here before, and went.
        own[0].clone(),
    ] {
        let now = read(&[&other]);
        assert!(!had.contains(&now[0]), "{other}");
        had.extend(now);
    }
    // Two by one id are two, wherever each stands, and so are two that are the same as a whole.
    let both = read(&[&own[0], &own[1]]);
    assert_ne!(both[0], both[1]);
    assert_eq!(read(&[&own[1], &own[0]]), [both[1], both[0]]);
    assert_eq!(read(&[&own[1]]), [both[1]]);
    let same = read(&[&own[1], &own[1]]);
    assert!(same[0] == both[1] && same[1] != both[1], "{same:?}");
    // Nobody could tell which of those went.
    assert_eq!(read(&[&own[1]]), [both[1]]);
}

/// The service goes by the name that the model gave a call. Where two that wait have one, it refuses two decisions of that
/// name, and takes a single one for both.
#[test]
fn nothing_is_sent_while_two_calls_that_wait_have_one_name() {
    let of = |id: u32, name: &str, tool: &str| pending(&numbered(id), name, tool, "{}");
    let [first, second] = [of(31, "call-6", "list"), of(32, "call-6", "extract")];
    let ids = [31, 32].map(|id| numbered(id).parse::<InteractionId>().unwrap());
    // Whichever a person chose on while it waited alone.
    for alone in [&first, &second] {
        let world = World::new();
        let keeps = |calls: &[&String]| {
            world.keeps(waiting(), |held| {
                held.pending = calls.iter().map(|it| (*it).clone()).collect();
            });
        };
        keeps(&[alone]);
        let mut state = world.open(&chat_path(waiting()));
        let its = ids[usize::from(alone == &second)];
        let single = all_of(&press(&state, its, true).unwrap());
        keeps(&[&first, &second]);
        world.run(&mut state, Command::Reload);
        let [first, second] = ids.map(|id| now(&state, id));
        let on = |ask: &Pending| Command::Choose(waiting(), ask.clone(), Choice::Approve);
        assert_eq!(state.check(&on(&second)), Err(Refusal::ChoicesChanged));
        run(&mut state, [on(&first)]);
        let one = Decided {
            ask: first.id,
            call: first.call.id.clone(),
            decision: Decision::Approve { always: false },
        };
        let other = Decided {
            ask: second.id,
            ..one.clone()
        };
        let why = Refusal::Unfinished("1 of 2 chosen".to_owned());
        for sent in [
            single,
            vec![one.clone()],
            vec![other.clone()],
            vec![one, other],
        ] {
            for ask in [&first, &second] {
                let decide = Command::Decide(waiting(), ask.clone(), true, sent.clone());
                assert_eq!(state.check(&decide), Err(why.clone()), "{decide:?}");
            }
        }
        assert!(posts(&state).is_empty());
    }
}

/// What couldn't be read again shows on, so its calls are the ones that they were, before the next good read and after it.
#[test]
fn a_read_that_fails_makes_no_call_another_and_brings_no_notice_back() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let before = calls().map(|call| number(&state, call));
    let key = NoticeKey::Waits(waiting());
    run(&mut state, [Command::Dismiss(key.clone()), Command::Reload]);
    state.told();
    state.settle_with(|it| match it {
        Request::Session(..) => Some(it.failed(silence())),
        _ => world.answer(it),
    });
    assert!(state.shown_chat().unwrap().thread().error().is_some());
    assert_eq!(calls().map(|call| number(&state, call)), before);
    state.told();
    world.run(&mut state, Command::Reload);
    assert!(state.shown_chat().unwrap().thread().error().is_none());
    assert_eq!(calls().map(|call| number(&state, call)), before);
    assert_eq!(state.notices().get(&key), None);
    assert_eq!(state.told(), [""; 0]);
}

/// What was sent and didn't arrive waits on as it was, and is no news.
#[test]
fn a_call_that_comes_back_after_its_decision_failed_is_the_one_it_was() {
    let world = World::new();
    let (mut state, _) = sent(&world);
    let before = calls().map(|call| number(&state, call));
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    assert!(state.shown_chat().unwrap().asks(None).is_empty());
    hear(
        &mut state,
        &post,
        [Heard::Refused(Trouble::Failed(silence()))],
    );
    world.settle(&mut state);
    assert_eq!(calls().map(|call| number(&state, call)), before);
}

#[test]
fn calls_that_took_the_place_of_others_have_nothing_chosen_on_them() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let before = last(&mut state);
    // Named as the ones before, as the next answer's calls can be.
    world.keeps(waiting(), |held| {
        held.pending = vec![
            pending(&numbered(33), "call-6", "extract", "{}"),
            pending(&numbered(34), "call-5/c1", "list", "{}"),
        ];
    });
    world.run(&mut state, Command::Reload);
    let told = format!("{WENT}, in \u{201c}Hello?\u{201d}.");
    assert!(state.told().contains(&told));
    let none = Refusal::Unfinished("0 of 2 chosen".to_owned());
    assert_eq!(state.shown_chat().unwrap().decisions(), Err(none.clone()));
    let on = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Approve);
    for old in [before, on] {
        assert_eq!(state.check(&old), Err(Refusal::NotThere));
    }
}

#[test]
fn decisions_with_no_answer_are_in_doubt_until_the_session_says_and_are_not_sent_again() {
    for is_taken in [false, true] {
        let world = World::new();
        let (mut state, again) = sent(&world);
        let post = posts(&state).remove(0);
        hear(
            &mut state,
            &post,
            [Heard::Refused(Trouble::Failed(silence()))],
        );
        let key = NoticeKey::Decided(waiting());
        let doubt = "No answer came to your decisions, so they may have arrived. ";
        let told = state.told();
        assert!(told.len() == 1 && told[0].starts_with(doubt), "{told:?}");
        assert_eq!(state.notices().get(&key).unwrap().text, told[0]);
        let shown = state.trouble_of_decisions(waiting()).unwrap();
        assert!(shown.of_decisions().starts_with(doubt));
        assert_eq!(posts(&state), []);
        assert_eq!(state.check(&again), Err(Refusal::Undecided));
        for call in calls() {
            assert_eq!(press(&state, call, true), Err(Refusal::Undecided));
        }
        // One read can come before the service has noticed: it says nothing yet.
        let read = |it: &Request| matches!(it, Request::Session(..));
        let first = state.waits_for().into_iter().find(|it| read(&it.request));
        world.give(&mut state, &first.unwrap());
        assert_eq!(state.check(&again), Err(Refusal::Undecided));
        if is_taken {
            world.keeps(waiting(), |held| held.pending.clear());
        }
        world.settle(&mut state);
        assert_eq!(state.notices().get(&key), None);
        assert_eq!(posts(&state), []);
        let said = state.told();
        if is_taken {
            let gone = format!("{UNCLEAR}, in \u{201c}Hello?\u{201d}.");
            assert_eq!(said, [gone]);
            // It is there to be read too.
            let shown = state.trouble_of_decisions(waiting()).unwrap();
            assert_eq!(shown.of_decisions(), format!("{UNCLEAR}."));
        } else {
            assert_eq!(
                state.trouble_of_decisions(waiting()),
                Some(&Trouble::NotDecided)
            );
            assert_eq!(said.len(), 1, "{said:?}");
            assert_eq!(approved(&state), ASKED_AGAIN, "one press sends them again");
            assert_eq!(state.check(&again), Ok(()));
        }
    }
}

#[test]
fn a_doubt_about_decisions_stays_while_the_session_cannot_be_read() {
    let world = World::new();
    let (mut state, again) = sent(&world);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Refused(Trouble::Died)]);
    state.settle_with(|it| match it {
        Request::Session(..) => Some(it.failed(silence())),
        _ => world.answer(it),
    });
    let key = NoticeKey::Decided(waiting());
    assert_eq!(state.check(&again), Err(Refusal::Undecided));
    assert!(state.notices().get(&key).is_some());
    // Whoever wants to know no more goes on.
    run(&mut state, [Command::Dismiss(key)]);
    assert_eq!(state.trouble_of_decisions(waiting()), None);
    // What shows may still be old, and they go only once it was read.
    assert!(state.shown_chat().unwrap().thread().error().is_some());
    run(&mut state, [again]);
    assert_eq!(posts(&state), []);
    world.settle(&mut state);
    assert_eq!(posts(&state).len(), 1);
}

/// What was read before is old until a read comes through, also while one is tried again, so nothing goes by it.
#[test]
fn an_approval_goes_by_no_session_that_is_old_whatever_try_is_under_way() {
    let world = World::new();
    let away = |state: &mut State| {
        state.settle_with(|it| match it {
            Request::Session(..) => Some(it.failed(silence())),
            _ => world.answer(it),
        });
    };
    let is_old = |state: &State| {
        let thread = state.shown_chat().unwrap().thread();
        thread.shown().is_some() && thread.error().is_some()
    };
    let is_offered = |state: &State| {
        let again = state.control(&Focus::View(InView::Reload));
        again.is_some_and(|it| it.label == "Read the session again")
    };
    let mut state = world.open(&chat_path(waiting()));
    run(&mut state, [Command::Reload]);
    away(&mut state);
    assert!(is_old(&state) && is_offered(&state));
    // The next try is on its way: why stands there still, and what tries it says so.
    run(&mut state, [Command::Reload]);
    assert!(is_old(&state) && !is_offered(&state));
    let again = Focus::View(InView::Reload);
    assert_eq!(state.control(&again).unwrap().label, "Trying again\u{2026}");
    let send = last(&mut state);
    let decided = all_of(&send);
    state.told();
    run(&mut state, [send]);
    assert_eq!(posts(&state), []);

    // A message takes the place of the read, which makes what shows no newer.
    let mut written = state.clone();
    run(&mut written, [Command::Say(here(waiting()), message("w"))]);
    assert!(is_old(&written));
    let is_decided = |it: &Listen| matches!(it.source, Source::Decisions(..));
    assert!(!posts(&written).iter().any(is_decided));

    let mut failed = state.clone();
    away(&mut failed);
    assert!(is_old(&failed));
    assert_eq!(posts(&failed), []);
    let old = Trouble::Withheld(Refusal::CallsOld);
    assert_eq!(failed.trouble_of_decisions(waiting()), Some(&old));
    assert_eq!(approved(&failed), ASKED_AGAIN, "the rest stay chosen");

    world.settle(&mut state);
    assert!(!is_old(&state) && !is_offered(&state));
    let gone: Vec<_> = posts(&state).into_iter().map(|it| it.source).collect();
    let [Source::Decisions(.., went)] = &gone[..] else {
        panic!("{gone:?}")
    };
    assert_eq!(*went, decided);
}

#[test]
fn choices_are_kept_until_the_service_has_them() {
    let returned = Heard::Update(Update::Returned {
        agent: None,
        call: parse("\"call-6\""),
        output: "{}".to_owned(),
    });
    for (before, is_taken) in [
        (vec![], false),
        (vec![returned.clone()], false),
        (vec![returned, committed()], true),
        (vec![text(None, "So")], true),
    ] {
        let world = World::new();
        let (mut state, _) = sent(&world);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [Heard::Started]);
        hear(&mut state, &post, before.clone());
        hear(&mut state, &post, [ended(Ending::Cut(None))]);
        let told = state.told();
        let said = "The answer stopped before it said whether your decisions were taken, in \
                    \u{201c}Hello?\u{201d}.";
        assert_eq!(told.iter().any(|it| it == said), !is_taken, "{told:?}");
        // The service keeps the calls waiting until it has them.
        world.settle(&mut state);
        let kept = if is_taken { [None; 2] } else { ASKED_AGAIN };
        assert_eq!(approved(&state), kept, "{before:?}");
        let trouble = state.trouble_of_decisions(waiting());
        assert_eq!(trouble.is_some(), !is_taken);
    }
}

#[test]
fn a_note_is_kept_as_it_was_written_and_nothing_is_sent_from_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, _] = calls();
    let deny = Command::Choose(waiting(), ask_of(main), Choice::Deny);
    let noted = number(&state, main);
    let write = Command::Write(Field::Note(noted), "not\nnow".to_owned());
    let at = Focus::View(InView::Note(noted));
    assert_eq!(state.control(&at), None, "until the person asks for it");
    run(&mut state, [Command::AddNote(noted), deny, write]);
    assert_eq!(state.control(&Focus::View(InView::AddNote(noted))), None);
    let note = state.control(&Focus::View(InView::Note(noted))).unwrap();
    assert_eq!(note.kind, Kind::Lines);
    let elsewhere = Command::Open(Location::read(&chat_path(plain())));
    world.run(&mut state, elsewhere);
    let side = format!("{}?agent={}", chat_path(waiting()), paused());
    for path in [side, chat_path(waiting())] {
        world.run(&mut state, Command::Open(Location::read(&path)));
    }
    let chosen = state.shown_chat().unwrap().chosen(noted);
    assert_eq!((chosen.approves, &*chosen.note), (Some(false), "not\nnow"));
    let send = all_of(&press(&state, calls()[1], true).unwrap());
    let note = "not\nnow".to_owned();
    assert_eq!(send[0].decision, Decision::Deny { note });
    assert_eq!(posts(&state), []);
}

/// Nothing waits in a session that is gone, which is known once it is read.
#[test]
fn the_notice_of_calls_that_wait_goes_with_their_session() {
    let key = NoticeKey::Waits(waiting());
    for is_shown in [true, false] {
        let world = World::new();
        let mut state = world.open(&chat_path(waiting()));
        if !is_shown {
            let elsewhere = Location::read(&chat_path(plain()));
            world.run(&mut state, Command::Open(elsewhere));
        }
        assert!(state.notices().get(&key).is_some());
        let mut sessions = world.store.sessions.lock().unwrap();
        sessions.all.retain(|it| it.id != waiting().to_string());
        drop(sessions);
        // The service tells nobody that a session went. One that doesn't show is read as the person follows its notice.
        let reads = match is_shown {
            true => Command::Reload,
            false => Command::Open(state.notices().get(&key).unwrap().to.clone()),
        };
        world.run(&mut state, reads);
        assert_eq!(state.notices().get(&key), None, "{is_shown}");
    }
}

/// Who a call says it is of, and what approving it for always would add.
fn asks(state: &State, call: InteractionId) -> (String, String) {
    (state.whose(&now(state, call)).unwrap(), adds(state, call))
}

const WENT: &str = "The calls you had chosen on wait no more. What you chose wasn't sent";
/// The same where the choices had been sent, and may have arrived.
const UNCLEAR: &str = "The earlier calls of list and start_subagent wait no more. Whether your choices decided them isn't known";
const UNTOLD: &str = "It can't be told which agent asks";

/// The main agent's model names its own calls, and can name one as the service names a sub-agent's.
#[test]
fn a_call_is_of_the_agent_that_was_read_to_make_it_whatever_its_name_says() {
    let world = World::new();
    let [_, side] = calls();
    let made = |id: &str| {
        let tour = context(TOUR).to_string();
        turn(
            1,
            &[
                asked("Hello?"),
                called("call-5", "start_subagent", "{}"),
                called(id, "list", "{}"),
                returned("call-5", &launched(&numbered(20), &tour)),
            ],
        )
    };
    world.keeps(waiting(), |held| {
        held.pending.remove(0);
        held.turns = vec![made("call-5/zz")];
        held.pending[0] = pending(&numbered(32), "call-5/zz", "list", "{}");
    });
    let mut state = world.open(&chat_path(waiting()));
    let on = |place: &str| format!("Adds a rule to {place} and everything below it.");
    let main = ("The main agent".to_owned(), on("share/psyops"));
    assert_eq!(asks(&state, side), main);
    let notice = NoticeKey::Waits(waiting());
    let of = |state: &State| {
        let notice = state.notices().get(&notice).unwrap();
        (notice.text.clone(), notice.to.to_string())
    };
    let said = "list (main agent) waits for a decision, in \u{201c}Hello?\u{201d}";
    assert_eq!(of(&state), (said.to_owned(), chat_path(waiting())));
    // Both wait with one of that name, and nothing says which is which.
    world.keeps(waiting(), |held| {
        held.turns = vec![made("call-5/c1")];
        held.pending = vec![
            pending(&numbered(32), "call-5/c1", "list", "{}"),
            pending(&numbered(33), "call-5/c1", "list", "{}"),
        ];
    });
    world.run(&mut state, Command::Reload);
    let untold = format!("{UNTOLD}, so where a rule would go isn't known.");
    assert_eq!(asks(&state, side), (UNTOLD.to_owned(), untold));
}

/// Until the turns of the sub-agent are read that a call seems to be of, nobody can tell whose it is. They are read for it.
#[test]
fn whose_a_call_is_is_said_once_the_turns_it_is_in_are_read() {
    let world = World::new();
    let [_, side] = calls();
    world.keeps(waiting(), |held| drop(held.pending.remove(0)));
    let mut state = State::new(Start {
        location: Location::read(&chat_path(waiting())),
        ..Start::in_zone(Zone::UTC)
    });
    let is_side = |it: &Request| matches!(it, Request::Subagent(..));
    state.settle_with(|it| world.answer(it).filter(|_| !is_side(it)));
    let untold = format!("{UNTOLD}, so where a rule would go isn't known.");
    assert_eq!(asks(&state, side), (UNTOLD.to_owned(), untold.clone()));
    let always = Command::Choose(waiting(), ask_of(side), Choice::Always(true));
    assert_eq!(state.check(&always), Err(Refusal::Unfinished(untold)));
    assert_eq!(state.told(), [""; 0], "it is told once, with whose it is");
    let waits = state.waits_for();
    assert!(waits.len() == 1 && is_side(&waits[0].request), "{waits:?}");
    let mut failed = state.clone();
    failed.settle_with(|it| Some(it.failed(silence())));
    assert_eq!(asks(&failed, side).0, UNTOLD);
    assert_eq!(failed.waits_for(), [], "it isn't asked for without end");
    let said = |who: &str| format!("list ({who}) waits for a decision, in \u{201c}Hello?\u{201d}");
    assert_eq!(failed.told(), [said("which agent isn't known")]);
    world.settle(&mut state);
    assert_eq!(asks(&state, side).0, "Sub-agent \u{201c}Survey\u{201d}");
    assert!(asks(&state, side).1.contains(" to tour and"));
    assert_eq!(state.told(), [said("sub-agent \u{201c}Survey\u{201d}")]);
}

/// A space that only looks like the common one can make one name pass for another, so it is marked wherever the name of what
/// is decided on, or of who asks, is said.
#[test]
fn a_tool_s_and_an_agent_s_name_hide_no_space_where_a_person_decides() {
    let world = World::new();
    let [main, side] = calls();
    let name = "Sur\u{A0}vey";
    world.chats.borrow_mut().rename_agents(name);
    world.keeps(waiting(), |held| {
        held.pending[0] = held.pending[0].replace("start_subagent", "start\u{202F}subagent");
        for child in &mut held.children {
            *child = child.replace("Survey", name);
        }
    });
    let start = Start {
        location: Location::read(&chat_path(waiting())),
        ..Start::in_zone(Zone::UTC)
    };
    let (state, told) = world.open_telling(start);
    let tool = "start\u{FFFD}subagent";
    let agent = "Sub-agent \u{201c}Sur\u{FFFD}vey\u{201d}";
    let said = format!(
        "2 calls wait for decisions: {tool} (main agent), list (sub-agent \u{201c}Sur\u{FFFD}vey\u{201d}), in \u{201c}Hello?\u{201d}"
    );
    assert_eq!(told, [said]);
    assert_eq!(asks(&state, side).0, agent);
    assert_eq!(
        adds(&state, main),
        format!("The service lists no tool called {tool}, so what a rule would allow isn't known.")
    );
    let label = |control| state.control(&Focus::View(control)).unwrap().label;
    assert_eq!(
        label(InView::Always(number(&state, main))),
        format!("Always allow {tool}")
    );
    assert_eq!(
        state.always_label(&now(&state, main)),
        format!("Always allow {tool}")
    );
}

/// The answer to an interrupting message comes to its end while nobody knows what became of the decisions.
#[test]
fn another_answer_says_nothing_of_the_decisions_and_the_doubt_ends_as_the_session_is_read() {
    let world = World::new();
    let (mut state, _) = sent(&world);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Refused(Trouble::Died)]);
    let key = NoticeKey::Decided(waiting());
    state.settle_with(|it| match it {
        Request::Session(..) => Some(it.failed(silence())),
        _ => world.answer(it),
    });
    state.told();
    let interrupts = Command::Say(here(waiting()), message("Stop.").interrupting());
    run(&mut state, [interrupts]);
    let post = posts(&state).remove(0);
    let answer = [
        Heard::Started,
        took(41, "Stop."),
        text(None, "So"),
        committed(),
        ended(Ending::Done),
    ];
    hear(&mut state, &post, answer);
    let queued = "Sub-agent \u{201c}Survey\u{201d}: queued.";
    assert_eq!(state.told(), [queued], "nothing was seen of the decisions");
    assert!(state.notices().get(&key).is_some());
    world.keeps(waiting(), |held| held.pending.clear());
    world.settle(&mut state);
    let told = format!("{UNCLEAR}, in \u{201c}Hello?\u{201d}.");
    assert_eq!(
        state.told(),
        [told.as_str(), "Sub-agent \u{201c}Survey\u{201d}: paused."]
    );
    assert_eq!(state.notices().get(&key), None);
    let shown = state.trouble_of_decisions(waiting());
    assert_eq!(shown.unwrap().of_decisions(), format!("{UNCLEAR}."));
}

/// Decisions that may have arrived, and that the person was handed back, can still be what decided the calls.
#[test]
fn nobody_is_told_that_someone_else_decided_where_their_own_decisions_may_have() {
    for is_dismissed in [false, true] {
        let world = World::new();
        let (mut state, _) = sent(&world);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [Heard::Refused(Trouble::Died)]);
        if is_dismissed {
            let key = NoticeKey::Decided(waiting());
            run(&mut state, [Command::Dismiss(key)]);
        }
        world.settle(&mut state);
        let told = state.told().join(" ");
        assert!(!told.contains("weren't taken"), "{told}");
        let deny = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Deny);
        run(&mut state, [deny]);
        world.keeps(waiting(), |held| held.pending.clear());
        world.run(&mut state, Command::Reload);
        let told = format!("{UNCLEAR}, in \u{201c}Hello?\u{201d}.");
        assert_eq!(state.told(), [told], "{is_dismissed}");
    }
}

/// One call was decided on after the rest had been sent, and that never went out. Nobody is told that it may have.
#[test]
fn what_was_never_sent_is_said_apart_from_what_may_have_arrived() {
    for (count, tail) in [(1, "one more, of extract,"), (2, "2 more, of extract,")] {
        let world = World::new();
        let (mut state, _) = sent(&world);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [Heard::Refused(Trouble::Died)]);
        world.settle(&mut state);
        let more = [51, 52].map(|it| pending(&numbered(it), &format!("c{it}"), "extract", "{}"));
        world.keeps(waiting(), |held| {
            held.pending.extend_from_slice(&more[..count]);
        });
        world.run(&mut state, Command::Reload);
        // The sub-agent's was asked again, so the last of these doesn't send them.
        for number in [51, 52].into_iter().take(count) {
            decide(&mut state, numbered(number).parse().unwrap(), true);
        }
        world.keeps(waiting(), |held| held.pending.clear());
        world.run(&mut state, Command::Reload);
        let shown = state.trouble_of_decisions(waiting()).unwrap();
        let said = format!("{UNCLEAR}. What you chose on {tail} wasn't sent.");
        assert_eq!(shown.of_decisions(), said);
    }
}

/// The service denies every call that waits as it takes an interrupting message, so nobody else need have acted.
#[test]
fn calls_that_the_person_s_own_message_answered_are_said_to_be_decided_by_nobody() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let deny = Command::Choose(waiting(), ask_of(calls()[0]), Choice::Deny);
    let interrupts = Command::Say(here(waiting()), message("Stop.").interrupting());
    run(&mut state, [deny, interrupts]);
    let post = posts(&state).remove(0);
    let answer = [
        Heard::Started,
        took(41, "Stop."),
        committed(),
        ended(Ending::Done),
    ];
    hear(&mut state, &post, answer);
    world.keeps(waiting(), |held| held.pending.clear());
    world.settle(&mut state);
    let told = format!("{WENT}, in \u{201c}Hello?\u{201d}.");
    let [queued, paused] =
        ["queued", "paused"].map(|it| format!("Sub-agent \u{201c}Survey\u{201d}: {it}."));
    assert_eq!(state.told(), [queued, told, paused]);
}

/// The sub-agent's call is approved for always, beside the main agent's, and what the service has changes before that is
/// sent.
fn ticked(world: &World) -> (State, Command) {
    let mut state = world.open(&chat_path(waiting()));
    let always = Command::Choose(waiting(), ask_of(calls()[1]), Choice::Always(true));
    run(&mut state, [always]);
    let send = last(&mut state);
    state.told();
    assert_eq!(state.check(&send), Ok(()));
    (state, send)
}

const TAKEN_BACK: &str = "What \u{201c}Always allow list\u{201d} would add isn't what it was as you ticked it, so that was \
                          taken back. Nothing was sent. Look at it again, in \u{201c}Hello?\u{201d}.";

#[test]
fn an_always_that_would_add_something_else_than_was_said_is_taken_back_and_not_sent() {
    type Change = fn(&World);
    let cases: [(&str, Change); 4] = [
        ("the agent works over another context", |world| {
            let (tour, other) = (context(TOUR).to_string(), context(SHARE).to_string());
            for (_, child, _) in &mut world.chats.borrow_mut().workers {
                *child = child.replace(&tour, &other);
            }
            world.keeps(waiting(), |held| {
                for child in &mut held.children {
                    *child = child.replace(&tour, &other);
                }
            });
        }),
        ("nobody can say whose it is", |world| {
            let same = pending(&numbered(33), "call-5/c1", "list", "{}");
            world.keeps(waiting(), |held| held.pending.push(same));
        }),
        ("the context has another name", |world| {
            let name = mikoshi_domain::contexts::Name::new("theirs").unwrap();
            let tour = context(TOUR).to_string();
            world.store.contexts.rename(&tour, name.as_str()).unwrap();
        }),
        ("the main agent made it", |world| {
            world.keeps(waiting(), |held| {
                let turn = &mut held.turns[0];
                let own = called("call-5/c1", "list", "{}");
                *turn = turn.replacen(r#""items":["#, &format!(r#""items":[{own},"#), 1);
            });
        }),
    ];
    for (what, change) in cases {
        let world = World::new();
        let (mut state, send) = ticked(&world);
        change(&world);
        // The names of contexts are read again as the service tells of one.
        let events = the_events(&state);
        let renamed = Happening::ContextPut {
            context: context(TOUR),
            parent: None,
            how: Put::Renamed,
        };
        state.hear(&events, happened(renamed));
        world.run(&mut state, Command::Reload);
        let told = state.told();
        assert!(told.contains(&TAKEN_BACK.to_owned()), "{what}: {told:?}");
        assert!(state.check(&send).is_err(), "{what}");
        assert_eq!(posts(&state), [], "{what}");
        let chosen = chosen(&state, calls()[1]);
        assert_eq!((chosen.approves, chosen.always), (None, false), "{what}");
    }
}

/// The rule stays the same where a context is called something else, but not what a person reads of it and agrees to.
#[test]
fn a_press_on_always_means_another_thing_once_it_says_something_else() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let side = calls()[1];
    let always = Command::Choose(waiting(), ask_of(side), Choice::Always(true));
    let call = number(&state, side);
    let at = Focus::View(InView::Always(call));
    let (said, meant) = (adds(&state, side), state.meaning(&at, &always));
    assert!(meant.is_some());
    world.run(&mut state, Command::Reload);
    assert_eq!(state.meaning(&at, &always), meant, "it says the same");
    let tour = context(TOUR).to_string();
    world.store.contexts.rename(&tour, "theirs").unwrap();
    let renamed = Happening::ContextPut {
        context: context(TOUR),
        parent: None,
        how: Put::Renamed,
    };
    state.hear(&the_events(&state), happened(renamed));
    world.settle(&mut state);
    assert_ne!(adds(&state, side), said);
    assert_ne!(state.meaning(&at, &always), meant);
    // Where what it adds isn't known, a press means still which way it turns.
    world.run(
        &mut state,
        Command::Open(Location::read(&chat_path(plain()))),
    );
    assert_eq!(state.allows(call), None);
    let off = Command::Choose(waiting(), ask_of(side), Choice::Always(false));
    let [on, off] = [&always, &off].map(|it| state.meaning(&at, it));
    assert!(on.is_some() && off.is_some() && on != off, "{on:?} {off:?}");
}

/// While nobody tells what others change, a context's old name can come to be another's. Who reads everything again sees both by
/// the names that they have by then, in the tree and in what always adds alike.
#[test]
fn what_always_adds_is_said_by_the_name_that_all_is_read_by_again() {
    let world = World::new();
    let mut state = lost(&world);
    let side = calls()[1];
    let [tour, share] = [TOUR, SHARE].map(|it| context(it).to_string());
    world.store.contexts.rename(&tour, "theirs").unwrap();
    world.store.contexts.rename(&share, "tour").unwrap();
    world.run(&mut state, Command::Reload);
    let tree = state.tree(TreeId::Side).unwrap();
    let names = tree.names(context(SHARE)).unwrap();
    assert_eq!(names.last().unwrap(), "tour");
    let said = adds(&state, side);
    assert!(said.contains("Adds a rule to theirs and"), "{said}");
}

/// Also where the person's own choice on the other call brings it to that.
#[test]
fn a_press_that_comes_to_send_them_all_means_another_thing() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [first, last] = calls();
    let meant = |state: &State, approves: bool| {
        let call = number(state, last);
        let at = match approves {
            true => InView::Approve(call),
            false => InView::Deny(call),
        };
        let decides = state.decides(waiting(), &ask_of(last), approves).unwrap();
        let sends = matches!(decides, Command::Decide(..));
        (sends, state.meaning(&Focus::View(at), &decides).unwrap())
    };
    let both = |state: &State| [true, false].map(|approves| meant(state, approves));
    let kept = both(&state);
    assert!(kept.iter().all(|it| !it.0) && kept[0].1 != kept[1].1);
    let chooses = Command::Choose(waiting(), ask_of(first), Choice::Approve);
    world.run(&mut state, chooses);
    let sends = both(&state);
    assert!(sends.iter().all(|it| it.0) && sends[0].1 != sends[1].1);
    for (kept, sends) in kept.iter().zip(&sends) {
        assert_ne!(kept.1, sends.1);
    }
    // Changing one's mind on the other changes nothing of what a press here does.
    let chooses = Command::Choose(waiting(), ask_of(first), Choice::Deny);
    world.run(&mut state, chooses);
    assert_eq!(both(&state), sends);
}

/// What can't be read for now isn't otherwise, so the choice stays, and goes nowhere until it is known.
#[test]
fn an_always_whose_rule_cannot_be_read_now_stays_and_is_not_sent() {
    let world = World::new();
    let (mut state, send) = ticked(&world);
    // Whose it is stays known as the session is read again.
    world.run(&mut state, Command::Reload);
    let events = the_events(&state);
    let rules = vec![numbered(9).parse().unwrap()];
    let session = plain();
    let decided = happened(Happening::Decided { session, rules });
    state.hear(&events, decided.clone());
    assert_eq!(state.check(&send), Ok(()), "what was read still stands");
    state.settle_with(|it| match it {
        Request::Rules(_) => Some(it.failed(silence())),
        _ => world.answer(it),
    });
    let Err(Refusal::Unfinished(why)) = state.check(&send) else {
        panic!("{:?}", state.check(&send));
    };
    assert!(
        why.starts_with("Which rule that adds can't be read"),
        "{why}"
    );
    assert!(chosen(&state, calls()[1]).always);
    state.hear(&events, decided);
    world.settle(&mut state);
    assert_eq!(state.check(&send), Ok(()));
    // Nor is what the context is called.
    let renamed = Happening::ContextPut {
        context: context(TOUR),
        parent: None,
        how: Put::Renamed,
    };
    state.hear(&events, happened(renamed.clone()));
    state.settle_with(|it| match it {
        Request::Path(_) => Some(it.failed(silence())),
        _ => world.answer(it),
    });
    assert!(matches!(state.check(&send), Err(Refusal::Unfinished(_))));
    assert!(chosen(&state, calls()[1]).always);
    state.hear(&events, happened(renamed));
    world.settle(&mut state);
    assert_eq!(state.check(&send), Ok(()));
    assert_eq!(state.told(), [""; 0]);
}

/// The service runs an approved call before it keeps the turn with the decisions, and a sub-agent that the call starts
/// works on beside that.
#[test]
fn what_a_newly_started_sub_agent_does_is_no_sign_that_the_decisions_are_kept() {
    let started = |agent| {
        Heard::Update(Update::Started {
            agent,
            call: parse("\"call-6\""),
            target: context(TOUR),
            name: None,
        })
    };
    let by = |agent| {
        let citations = Vec::new();
        Heard::Update(Update::Committed { agent, citations })
    };
    let new = agent();
    for (heard, is_taken) in [
        (vec![started(new)], false),
        (
            vec![started(new), text(Some(new), "So"), by(Some(new))],
            false,
        ),
        (vec![started(new), committed()], true),
        // One that was asked for goes on only once its own decisions are kept, which all go together.
        (vec![started(paused())], true),
    ] {
        let world = World::new();
        let (mut state, _) = sent(&world);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [Heard::Started]);
        hear(&mut state, &post, heard.clone());
        hear(&mut state, &post, [ended(Ending::Cut(None))]);
        world.settle(&mut state);
        let kept = if is_taken { [None; 2] } else { ASKED_AGAIN };
        assert_eq!(approved(&state), kept, "{heard:?}");
        let trouble = state.trouble_of_decisions(waiting());
        assert_eq!(trouble.is_some(), !is_taken, "{heard:?}");
    }
}

/// Where a decision may have arrived, nobody is told beside it that nothing was sent.
#[test]
fn a_word_beside_a_doubt_does_not_say_that_nothing_was_sent() {
    let took_back = |before: Option<Trouble>| {
        let before = before.map(Box::new);
        let tools = "list".to_owned();
        Trouble::AlwaysOtherwise { tools, before }.of_decisions()
    };
    let calls = |count, tools: &str| Calls {
        count,
        tools: tools.to_owned(),
    };
    let unclear = Trouble::DecidedUnclear {
        sent: calls(1, "extract"),
        unsent: calls(0, ""),
    };
    assert!(took_back(None).contains("Nothing was sent."));
    for before in [unclear, Trouble::NotDecided, Trouble::WaitNoMore] {
        let said = took_back(Some(before.clone()));
        assert!(said.starts_with(&before.of_decisions()), "{said}");
        assert!(said.contains("was taken back."), "{said}");
        assert!(!said.contains("Nothing was sent"), "{said}");
    }
}

/// Both calls are approved in a client that was opened so, and Send is pressed.
fn pressed(world: &World, opened: impl Fn(&World) -> State) -> (State, Command) {
    let mut state = opened(world);
    let send = last(&mut state);
    state.told();
    run(&mut state, [send.clone()]);
    assert_eq!(posts(&state), [], "it goes on calls that may have changed");
    assert_eq!(state.check(&send), Err(Refusal::Checking));
    (state, send)
}

fn lost(world: &World) -> State {
    let mut state = world.open(&chat_path(waiting()));
    let events = the_events(&state);
    let gone = Heard::Events(events::Heard::Lost(silence()));
    hear(&mut state, &events, [gone]);
    state
}

#[test]
fn decisions_go_once_the_calls_were_read_again_whatever_is_heard() {
    type Way = fn(&World) -> State;
    let ways: [(&str, Way); 4] = [
        ("all is heard", |world| world.open(&chat_path(waiting()))),
        ("the connection is lost", lost),
        ("what listens broke down", |world| {
            let mut state = world.open(&chat_path(waiting()));
            let events = the_events(&state);
            hear(&mut state, &events, [Heard::Lost]);
            state
        }),
        ("it never connected", |world| {
            let mut state = State::new(Start {
                location: Location::read(&chat_path(waiting())),
                ..Start::in_zone(Zone::UTC)
            });
            world.settle(&mut state);
            state
        }),
    ];
    for (what, way) in ways {
        let world = World::new();
        let (mut state, send) = pressed(&world, way);
        world.settle(&mut state);
        let decided = all_of(&send);
        let gone: Vec<Source> = posts(&state).into_iter().map(|it| it.source).collect();
        let [Source::Decisions(.., went)] = &gone[..] else {
            panic!("{what}: {gone:?}")
        };
        assert_eq!(*went, decided, "{what}");
        assert_eq!(state.told(), Vec::<String>::new(), "{what}");
    }
}

/// Whatever keeps them back, they don't go later either, the person is told, and what they chose stays where it can.
#[test]
fn decisions_that_are_kept_back_never_go_and_the_person_is_told() {
    type Between = fn(&World, &mut State);
    let kept_back = "Your decisions weren't sent.";
    let cases: [(&str, Between, &str, [Option<bool>; 2]); 6] = [
        (
            "one is another call",
            |world, _| {
                world.keeps(waiting(), |held| {
                    held.pending.remove(1);
                    let id = calls()[1].to_string();
                    held.pending
                        .push(pending(&id, "call-5/c1", "extract", "{}"));
                });
            },
            "A call you had chosen on has changed since. Nothing was sent.",
            [Some(true), None],
        ),
        (
            "one is another agent's than it showed",
            |world, _| {
                world.keeps(waiting(), |held| {
                    let made = [asked("Go on"), called("call-5/c1", "list", "{}")];
                    held.turns.push(turn(9, &made));
                });
            },
            "Your decisions weren't sent. Another agent may have made one of the calls",
            ASKED_AGAIN,
        ),
        (
            "the read takes too long",
            |_, state| {
                let waits = state.waits_for().into_iter();
                let mut ends = waits.filter(|it| matches!(it.request, Request::Pause(_)));
                let end = ends.next().unwrap();
                assert_eq!(end.request, Request::Pause(Duration::from_secs(10)));
                state.answer(&end, Answer::Paused);
                let send = press(state, calls()[1], true);
                assert!(matches!(send, Ok(Command::Decide(..))), "it is there again");
            },
            "Your decisions weren't sent. Reading the calls again takes long, and goes on.",
            ASKED_AGAIN,
        ),
        (
            "one more waits",
            |world, _| {
                let other = pending(&numbered(33), "call-9", "extract", "{}");
                world.keeps(waiting(), |held| held.pending.push(other));
            },
            kept_back,
            [Some(true); 2],
        ),
        (
            "a message goes first",
            |_, state| run(state, [Command::Say(here(waiting()), message("wait"))]),
            kept_back,
            // Until that has gone, nothing can be decided.
            [Some(true); 2],
        ),
        (
            "they can't be read",
            |world, state| {
                state.settle_with(|it| match it {
                    Request::Session(..) => Some(it.failed(silence())),
                    _ => world.answer(it),
                });
            },
            kept_back,
            ASKED_AGAIN,
        ),
    ];
    for (what, between, said, chosen) in cases {
        let world = World::new();
        let (mut state, _) = pressed(&world, lost);
        between(&world, &mut state);
        world.settle(&mut state);
        let told = state.told();
        assert!(
            told.iter().any(|it| it.starts_with(said)),
            "{what}: {told:?}"
        );
        world.run(&mut state, Command::Reload);
        let gone = posts(&state).into_iter();
        let gone = gone.filter(|it| matches!(it.source, Source::Decisions(..)));
        assert_eq!(gone.count(), 0, "{what}");
        assert_eq!(approved(&state), chosen, "{what}");
    }
}

/// What was said of the decisions before stays beside the word that an "always" was taken back.
#[test]
fn decisions_that_go_no_more_beside_another_word_are_said_not_to_have_gone() {
    let world = World::new();
    let (mut state, send) = sent(&world);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Refused(Trouble::Died)]);
    world.settle(&mut state);
    state.told();
    run(&mut state, [send]);
    world.keeps(waiting(), |held| held.pending.clear());
    world.settle(&mut state);
    assert_eq!(posts(&state), []);
    let shown = state.trouble_of_decisions(waiting()).unwrap();
    let said = format!("{UNCLEAR}. What you sent just now didn't go.");
    assert_eq!(shown.of_decisions(), said);
}

/// Where each read takes longer than decisions wait for it, each press would begin another, and none would ever go.
#[test]
fn a_press_goes_by_the_read_that_an_earlier_one_did_not_wait_for() {
    let ends = |state: &mut State| {
        let waits = state.waits_for().into_iter();
        let mut ends = waits.filter(|it| matches!(it.request, Request::Pause(_)));
        let end = ends.next().unwrap();
        state.answer(&end, Answer::Paused);
    };
    let read = |state: &State| {
        let mut waits = state.waits_for().into_iter();
        waits.find(|it| matches!(it.request, Request::Session(..)))
    };
    let cases = [
        ("it comes as they wait again", true, true, 1),
        ("they press as it has come", false, true, 1),
        ("they press long after", false, false, 0),
        ("it fails", false, true, 0),
    ];
    for (what, joins, is_soon, count) in cases {
        let world = World::new();
        let (mut state, send) = pressed(&world, |world| world.open(&chat_path(waiting())));
        let first = read(&state).unwrap();
        ends(&mut state);
        state.told();
        assert_eq!(read(&state), Some(first.clone()), "{what}: it goes on");
        if joins {
            run(&mut state, [send.clone()]);
            assert_eq!(
                read(&state),
                Some(first.clone()),
                "{what}: it does for both"
            );
        }
        let answer = if what == "it fails" {
            first.request.failed(silence())
        } else {
            world.answer(&first.request).unwrap()
        };
        state.answer(&first, answer);
        if !joins {
            let said = match what {
                "it fails" => "couldn't be read again",
                _ => "The calls are read now, so you can decide",
            };
            let told = state.told().join(" ");
            assert!(told.contains(said), "{what}: {told}");
            if !is_soon {
                ends(&mut state);
            }
            run(&mut state, [send]);
            assert_eq!(read(&state).is_none(), count == 1, "{what}");
        }
        assert_eq!(posts(&state).len(), count, "{what}");
    }
}

/// A person who went elsewhere after the press sees nothing of the session, so they are told.
#[test]
fn decisions_for_a_session_that_is_gone_are_said_not_to_have_gone() {
    let world = World::new();
    let (mut state, _) = pressed(&world, |world| world.open(&chat_path(waiting())));
    // Far enough that the session isn't kept for coming back to.
    for number in 0..8 {
        let to = if number % 2 == 0 { PSYOPS } else { TOUR };
        let to = Location::Context(context(to));
        run(&mut state, [Command::Open(to)]);
    }
    state.settle_with(|it| match it {
        Request::Session(..) => Some(it.failed(refusal(404, "not found"))),
        _ => world.answer(it),
    });
    assert_eq!(posts(&state), []);
    let told = state.told().join(" ");
    let said = "The session is gone, so your decisions weren't sent";
    assert!(told.contains(said), "{told}");
}

#[test]
fn a_refusal_is_still_told_where_an_always_is_taken_back_after_it() {
    let world = World::new();
    let (mut state, send) = ticked(&world);
    world.run(&mut state, send);
    let post = posts(&state).remove(0);
    let refused = Trouble::Failed(refusal(422, "no such thing"));
    let word = refused.of_decisions();
    hear(&mut state, &post, [Heard::Refused(refused)]);
    let same = pending(&numbered(33), "call-5/c1", "list", "{}");
    world.keeps(waiting(), |held| held.pending.push(same));
    world.run(&mut state, Command::Reload);
    let said = state.trouble_of_decisions(waiting());
    let said = said.unwrap().of_decisions();
    assert!(said.starts_with(&word), "{said}");
    assert!(said.contains("was taken back"), "{said}");
}

/// What it adds is still known once the session was read again, so it isn't kept back.
#[test]
fn an_always_on_a_sub_agent_s_call_goes_once_the_calls_were_read_again() {
    let world = World::new();
    let (mut state, send) = ticked(&world);
    world.run(&mut state, send);
    assert_eq!(posts(&state).len(), 1);
    assert_eq!(state.told(), [""; 0]);
}

/// Its answer can be from before the press, with the calls as they were then.
#[test]
fn a_read_that_was_under_way_as_decisions_were_sent_does_not_count() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let send = last(&mut state);
    run(&mut state, [Command::Reload]);
    let before = state.waits_for();
    run(&mut state, [send]);
    for wait in &before {
        world.give(&mut state, wait);
    }
    assert_eq!(posts(&state), []);
    world.settle(&mut state);
    assert_eq!(posts(&state).len(), 1);
}

/// How a target lies, in a word, and what it and the session's context are called.
fn lies(reach: Option<Reach>) -> (&'static str, String, String) {
    let say = |it: Option<Called>| it.map(|it| it.to_string()).unwrap_or_default();
    match reach {
        None => ("none", String::new(), String::new()),
        Some(Reach::Within(target)) => ("within", say(Some(target)), String::new()),
        Some(Reach::Outside { target, session }) => {
            ("outside", say(Some(target)), session.to_string())
        }
        Some(Reach::Unknown { target, session }) => ("unknown", say(target), session.to_string()),
    }
}

/// An approval can't be taken back, so whoever gives it is to know that it reaches beyond where they work. What isn't
/// known is never said to be within. The session is of share/psyops, and its sub-agent works over tour, which is outside.
#[test]
fn a_target_is_within_only_where_its_way_leads_through_the_context_of_the_session() {
    const ALIKE: u32 = 40;
    const NOBODY: u32 = 41;
    const HERE: &str = "share/psyops";
    let unread = "a context that is gone, or whose name can't be read";
    let of = |id: ContextId| format!(r#"{{"target":"{id}"}}"#);
    let named = |id: u32| of(context(id));
    let cases = [
        ("the context itself", named(PSYOPS), ("within", HERE, "")),
        (
            "one beneath it",
            named(TAPES),
            ("within", "share/psyops/tapes", ""),
        ),
        ("its parent", named(SHARE), ("outside", "share", HERE)),
        ("the root", of(ROOT), ("outside", "root", HERE)),
        ("another", named(TOUR), ("outside", "tour", HERE)),
        (
            "one named alike",
            named(ALIKE),
            ("outside", "share/psyops2", HERE),
        ),
        ("one that is gone", named(NOBODY), ("unknown", unread, HERE)),
        (
            "a path",
            r#"{"target":"share/psyops"}"#.to_owned(),
            ("unknown", "", HERE),
        ),
        (
            "a number",
            r#"{"target":7}"#.to_owned(),
            ("unknown", "", HERE),
        ),
        ("nothing", "{}".to_owned(), ("none", "", "")),
    ];
    // Either's call waits alone: the main agent's, and the sub-agent's.
    let askers = [(31, "call-6"), (32, "call-5/c1")];
    for (what, arguments, (lie, target, session)) in cases {
        for ((id, call), own) in askers.into_iter().zip(calls()) {
            let world = World::new();
            let alike = held(context(ALIKE), context(SHARE), "psyops2");
            world.store.contexts.put(alike);
            world.keeps(waiting(), |held| {
                let waits = pending(&numbered(id), call, "start_subagent", &arguments);
                held.pending = vec![waits];
            });
            let state = world.open(&chat_path(waiting()));
            let found = lies(state.reach(&now(&state, own)));
            let expected = (lie, target.to_owned(), session.to_owned());
            assert_eq!(found, expected, "{what}, of {call}");
        }
    }
}

/// While nobody tells what others change, a target can be moved outside and the client doesn't hear of it. So it isn't said
/// to be within until the feed is back and its way was read again since: not where the feed only breaks, not as the feed is lost, nor
/// before it is connected for the first time. That it is outside is said all the same, for that warns.
#[test]
fn a_target_is_not_said_to_be_within_while_the_feed_of_events_is_lost() {
    let place = |state: &State| lies(state.reach(&now(state, calls()[0]))).0;
    let feed = |state: &mut State, heard: events::Heard| {
        let events = the_events(state);
        hear(state, &events, [Heard::Events(heard)]);
    };
    let lose = [events::Heard::Reconnecting, events::Heard::Lost(silence())];
    for (is_first, heard) in lose
        .into_iter()
        .flat_map(|it| [(true, it.clone()), (false, it)])
    {
        let world = World::new();
        world.keeps(waiting(), |held| {
            let arguments = format!(r#"{{"target":"{}"}}"#, context(TAPES));
            held.pending[0] = pending(&numbered(31), "call-6", "start_subagent", &arguments);
        });
        let mut state = State::new(Start {
            location: Location::read(&chat_path(waiting())),
            ..Start::in_zone(Zone::UTC)
        });
        world.settle(&mut state);
        assert_eq!(place(&state), "unknown", "nobody listens yet");
        if !is_first {
            feed(&mut state, events::Heard::Connected { missed: false });
            world.settle(&mut state);
            assert_eq!(place(&state), "within");
        }
        feed(&mut state, heard);
        assert_eq!(place(&state), "unknown");

        // Another person moves it out, of which no event comes.
        let (tapes, tour) = (context(TAPES).to_string(), context(TOUR).to_string());
        world.store.contexts.relocate(&tapes, &tour, None).unwrap();
        world.settle(&mut state);
        assert_eq!(place(&state), "unknown");
        feed(&mut state, events::Heard::Connected { missed: false });
        assert_eq!(place(&state), "unknown", "its way was read before");
        world.settle(&mut state);
        assert_eq!(place(&state), "outside");
        feed(&mut state, events::Heard::Lost(silence()));
        assert_eq!(place(&state), "outside", "it warns still");
    }
}

/// The context of the session is itself wherever it is moved to.
#[test]
fn the_context_of_the_session_is_within_though_nobody_listens() {
    let world = World::new();
    world.keeps(waiting(), |held| {
        let arguments = format!(r#"{{"target":"{}"}}"#, context(PSYOPS));
        held.pending[0] = pending(&numbered(31), "call-6", "start_subagent", &arguments);
    });
    let mut state = world.open(&chat_path(waiting()));
    let events = the_events(&state);
    let lost = events::Heard::Lost(silence());
    hear(&mut state, &events, [Heard::Events(lost)]);
    let (place, target, _) = lies(state.reach(&now(&state, calls()[0])));
    assert_eq!((place, target.as_str()), ("within", "share/psyops"));
}

/// Nobody approves in a session that only reads, so no way is read for that. It isn't said to be on its way then.
#[test]
fn where_a_target_lies_is_not_known_where_nothing_may_be_changed() {
    let world = World::new();
    let mut state = State::new(Start {
        location: Location::read(&chat_path(waiting())),
        is_read_only: true,
        ..Start::in_zone(Zone::UTC)
    });
    world.settle(&mut state);
    let nameless = "a context whose name isn't known";
    let expected = ("unknown", nameless.to_owned(), nameless.to_owned());
    assert_eq!(lies(state.reach(&now(&state, calls()[0]))), expected);
}

/// The target's way is all that says it: while that is read, once it can't be read again, and as it is moved in and out. An
/// approval can't be taken back, so it isn't said to be within by a way that is being read again.
#[test]
fn where_a_target_lies_is_known_only_while_its_way_is() {
    let world = World::new();
    let place = |state: &State| lies(state.reach(&now(state, calls()[0]))).0;
    let is_its = |it: &Wait| it.request == Request::Path(context(TOUR));
    world.keeps(waiting(), |held| {
        let arguments = format!(r#"{{"target":"{}"}}"#, context(TOUR));
        held.pending[0] = pending(&numbered(31), "call-6", "start_subagent", &arguments);
    });
    let mut state = State::new(Start {
        location: Location::read(&chat_path(waiting())),
        ..Start::in_zone(Zone::UTC)
    });
    let connected = Heard::Events(events::Heard::Connected { missed: false });
    let events = the_events(&state);
    hear(&mut state, &events, [connected]);
    state.settle_with(|request| match request {
        Request::Path(id) if *id == context(TOUR) => None,
        request => world.answer(request),
    });
    assert_eq!(place(&state), "unknown", "it is being read");
    world.settle(&mut state);
    assert_eq!(place(&state), "outside");

    let contexts = &world.store.contexts;
    let id = context(TOUR).to_string();
    let events = the_events(&state);
    for (to, now) in [
        (context(PSYOPS), "within"),
        (ROOT, "outside"),
        (context(PSYOPS), "within"),
    ] {
        contexts.relocate(&id, &to.to_string(), None).unwrap();
        let moved = Happening::ContextPut {
            context: context(TOUR),
            parent: Some(to),
            how: Put::Moved,
        };
        hear(&mut state, &events, [happened(moved)]);
        assert!(state.waits_for().iter().any(is_its), "it is read again");
        assert_eq!(place(&state), "unknown", "it is on its way to {now}");
        world.settle(&mut state);
        assert_eq!(place(&state), now);
    }

    contexts.remove(&id);
    let gone = Heard::Events(events::Heard::Connected { missed: true });
    hear(&mut state, &events, [gone]);
    world.settle(&mut state);
    assert_eq!(place(&state), "unknown");
}
