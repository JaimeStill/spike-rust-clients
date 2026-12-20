//! Chat as a state: what is sent, what is heard, and what becomes of what a person wrote.

#[cfg(test)]
mod support;

use mikoshi_domain::chat::Decision;
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::contexts::Name;
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::chat::{answered, asked, turn};
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Change, Choice, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::router::{Key, Modifiers, Press, route};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Request, Source, Trouble};
use mikoshi_state::state::State;
use mikoshi_state::view::View;
use support::chat::{
    agent, calls, chat_path, committed, ended, hear, here, message, paused, posts, quiet, said,
    say, text, took, waiting, waits,
};
use support::states::{at, run};
use support::{PSYOPS, TOUR, World, context, refusal, silence};

fn write(text: &str) -> Command {
    Command::Write(Field::Message, text.to_owned())
}

fn failed() -> Heard {
    Heard::Refused(Trouble::Failed(silence()))
}

fn press(state: &State, key: Key, modifiers: Modifiers) -> Option<Result<Command, Refusal>> {
    let press = Press {
        modifiers,
        ..Press::from(key)
    };
    route(&press, &state.place(state.focus()), &state.shortcuts())
}

/// A session with an answer under way, which has said "one ".
fn answering(world: &World) -> State {
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    hear(
        &mut state,
        &post,
        [Heard::Started, took(61, "go"), text(None, "one ")],
    );
    state
}

#[test]
fn an_answer_streams_beside_a_rename_and_another_session() {
    let world = World::new();
    let mut state = answering(&world);
    let name = Name::new("theirs").unwrap();
    let rename = Command::Change(Change::RenameContext(context(TOUR), name));
    run(&mut state, [rename]);
    assert!(state.sending().is_some());
    let first = posts(&state).remove(0);
    hear(&mut state, &first, [text(None, "two ")]);

    run(
        &mut state,
        [Command::Open(Location::read(&chat_path(waiting())))],
    );
    assert_eq!(world.settle(&mut state), ["Renamed tour to theirs."]);
    run(&mut state, [say(here(waiting()), "also")]);
    let second = posts(&state).remove(1);
    hear(&mut state, &second, [Heard::Started, took(62, "also")]);
    for (listen, word) in [(&second, "a "), (&first, "three"), (&second, "b")] {
        hear(&mut state, listen, [text(None, word)]);
    }
    assert!(said(&state, waiting(), None).ends_with("also|a b"));

    run(
        &mut state,
        [Command::Open(Location::read(&chat_path(quiet())))],
    );
    assert!(said(&state, quiet(), None).ends_with("go|one two three"));
    assert_eq!(state.standing(quiet()), Standing::Answering);
    assert!(
        !state
            .waits_for()
            .iter()
            .any(|wait| matches!(wait.request, Request::Session(..))),
        "what streams isn't read too"
    );
}

#[test]
fn text_that_streams_grows_by_what_arrived() {
    let world = World::new();
    let mut state = answering(&world);
    let post = posts(&state).remove(0);
    let edition = |state: &State| {
        let chat = state.shown_chat().unwrap();
        chat.thread().shown().unwrap().edition()
    };
    let (before, was) = (edition(&state), said(&state, quiet(), None));
    hear(&mut state, &post, [text(None, "two")]);
    assert_eq!(said(&state, quiet(), None), format!("{was}two"));
    assert_eq!(edition(&state), before);
}

#[test]
fn a_draft_is_kept_for_each_place_and_goes_with_its_message() {
    let world = World::new();
    let mut state = world.open(&format!("{}/chat", at(PSYOPS)));
    run(&mut state, [write("new")]);
    let side = format!("{}?agent={}", chat_path(quiet()), agent());
    let places = [
        (chat_path(quiet()), "main"),
        (side, "side"),
        (chat_path(waiting()), "other"),
    ];
    for (path, text) in &places {
        world.run(&mut state, Command::Open(Location::read(path)));
        assert_eq!(state.draft(), "");
        run(&mut state, [write(text)]);
    }
    for (path, text) in &places {
        world.run(&mut state, Command::Open(Location::read(path)));
        assert_eq!(state.draft(), *text);
    }
    world.run(&mut state, Command::Open(Location::read(&places[0].0)));
    run(&mut state, [say(here(quiet()), "main")]);
    assert_eq!(state.draft(), "");
    world.settle(&mut state);
    let list = format!("{}/chat", at(PSYOPS));
    world.run(&mut state, Command::Open(Location::read(&list)));
    assert_eq!(state.draft(), "new");
}

#[test]
fn a_message_that_was_refused_comes_back_before_what_was_written_since() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(
        &mut state,
        [write("first"), say(here(quiet()), "first"), write("second")],
    );
    assert_eq!(state.sent_to(here(quiet())), Some(&message("first")));
    assert_eq!(
        state.check(&say(here(quiet()), "second")),
        Err(Refusal::Sending)
    );
    let post = posts(&state).remove(0);
    let refused = Heard::Refused(Trouble::Failed(refusal(422, "too long")));
    hear(&mut state, &post, [refused]);
    assert_eq!(state.draft(), "first\n\nsecond");
    let chat = state.shown_chat().unwrap();
    assert_eq!(chat.trouble().unwrap().to_string(), "too long");
    world.settle(&mut state);
    assert_eq!(state.draft(), "first\n\nsecond");
    assert_eq!(posts(&state), [], "it isn't sent again by itself");
}

#[test]
fn a_message_with_no_answer_that_arrived_after_all_leaves_the_draft_again() {
    for arrives_at in 0..=4 {
        let world = World::new();
        let mut state = world.open(&chat_path(quiet()));
        run(
            &mut state,
            [write("again"), say(here(quiet()), "again"), write("more")],
        );
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [failed()]);
        assert_eq!(state.draft(), "again\n\nmore");
        let mut reads = 0;
        while let Some(wait) = state.waits_for().first().cloned() {
            if let Request::Session(..) = wait.request {
                if reads == arrives_at {
                    let turn = turn(2, &[asked("again")]);
                    world.chats.borrow_mut().held(quiet()).turns.push(turn);
                }
                reads += 1;
            }
            world.give(&mut state, &wait);
        }
        let is_found = arrives_at < 4;
        assert_eq!(reads, if is_found { arrives_at + 1 } else { 4 });
        let expected = if is_found { "more" } else { "again\n\nmore" };
        assert_eq!(state.draft(), expected, "{arrives_at}");
        let trouble = state.shown_chat().unwrap().trouble();
        assert_eq!(trouble.is_none(), is_found, "{arrives_at}");
    }
}

#[test]
fn stopping_keeps_the_words_and_hears_no_more() {
    let world = World::new();
    let mut state = answering(&world);
    let post = posts(&state).remove(0);
    run(&mut state, [say(here(quiet()), "next")]);
    let escape = press(&state, Key::Escape, Modifiers::NONE);
    assert_eq!(escape, Some(Ok(Command::Stop(quiet()))));
    run(&mut state, [Command::Stop(quiet())]);
    assert_eq!(posts(&state), []);
    let before = state.clone();
    state.hear(&post, text(None, "late"));
    state.hear(&post, ended(Ending::Done));
    assert_eq!(state, before);
    assert_eq!(state.standing(quiet()), Standing::Stopped);
    assert_eq!(
        state.draft(),
        "next",
        "what had no answer yet may not have arrived"
    );
    assert!(said(&state, quiet(), None).ends_with("|one "));
    let mut chats = world.chats.borrow_mut();
    let kept = turn(2, &[asked("go"), answered("one two")]);
    chats.held(quiet()).turns.push(kept);
    drop(chats);
    world.settle(&mut state);
    let said = said(&state, quiet(), None);
    assert!(said.ends_with("A ghost.|go|one two"), "{said}");
    assert_eq!(state.check(&Command::Stop(quiet())), Err(Refusal::NotThere));
}

#[test]
fn an_answer_that_breaks_off_is_told_where_the_person_is() {
    for is_lost in [false, true] {
        let world = World::new();
        let mut state = answering(&world);
        world.run(&mut state, Command::Open(Location::HOME));
        let post = posts(&state).remove(0);
        let end = if is_lost {
            Heard::Lost
        } else {
            ended(Ending::Cut(Some(silence())))
        };
        hear(&mut state, &post, [end]);
        let expected = "The answer stopped before it ended, in \u{201c}Who was there?\u{201d}.";
        assert_eq!(state.take_news(), [expected]);
        let notice = state.notices().get(&NoticeKey::Broke(quiet())).unwrap();
        assert_eq!(notice.text, expected);
        assert_eq!(notice.to.to_string(), chat_path(quiet()));
        let to = notice.to.clone();
        world.run(&mut state, Command::Open(to));
        assert!(state.notices().is_empty());
        assert_eq!(state.take_news(), [""; 0]);
    }
}

#[test]
fn a_message_that_has_to_wait_shows_in_the_queue_once() {
    let world = World::new();
    let mut state = answering(&world);
    let side = paused();
    run(&mut state, [say(here(quiet()), "next")]);
    let [first, second] = posts(&state).try_into().unwrap();
    hear(&mut state, &second, [Heard::Queued(waits(62, "next"))]);
    assert_eq!(posts(&state), std::slice::from_ref(&first));
    let queue = |state: &State| {
        let chat = state.shown_chat().unwrap();
        let queued = chat.thread().shown().unwrap().queued().iter().flatten();
        queued.map(|it| it.message.text.clone()).collect::<Vec<_>>()
    };
    assert_eq!(queue(&state), ["next"]);
    hear(
        &mut state,
        &first,
        [committed(), took(62, "next"), text(None, "yes")],
    );
    assert_eq!(queue(&state), [""; 0]);
    assert!(said(&state, quiet(), None).ends_with("go|one |next|yes"));
    assert!(state.chat(quiet()).unwrap().asks(Some(side)).is_empty());
}

#[test]
fn an_answer_that_starts_while_another_ends_waits_for_its_turn() {
    let world = World::new();
    let mut state = answering(&world);
    run(&mut state, [say(here(quiet()), "next")]);
    let [first, second] = posts(&state).try_into().unwrap();
    assert!(!state.is_ready(&second, &Heard::Started));
    assert!(state.is_ready(&second, &Heard::Queued(waits(1, "next"))));
    hear(
        &mut state,
        &first,
        [text(None, "two"), committed(), ended(Ending::Done)],
    );
    hear(
        &mut state,
        &second,
        [Heard::Started, took(62, "next"), text(None, "yes")],
    );
    assert!(said(&state, quiet(), None).ends_with("go|one two|next|yes"));
}

#[test]
fn a_first_message_makes_its_session_and_goes_there() {
    let world = World::new();
    let list = format!("{}/chat", at(PSYOPS));
    for leaves in [false, true] {
        let mut state = world.open(&list);
        state.focus_is(Focus::View(InView::Message));
        let address = Address::New(context(PSYOPS));
        run(
            &mut state,
            [write("hi"), say(address, "hi"), write("and more")],
        );
        let post = posts(&state).remove(0);
        if leaves {
            run(&mut state, [Command::Begin(Task::RenameContext)]);
        }
        let made = world.chats.borrow_mut().make();
        hear(
            &mut state,
            &post,
            [Heard::Made(made.clone()), Heard::Started, took(61, "hi")],
        );
        assert_eq!(said(&state, made.id, None), "hi");
        assert_eq!(state.dialog().is_some(), leaves);
        let is_there = matches!(state.view(), View::Session(view) if view.session == made.id);
        assert_eq!(is_there, !leaves);
        assert_eq!(state.draft(), "and more");
        if !leaves {
            assert_eq!(state.focus(), &Focus::View(InView::Message));
            run(&mut state, [Command::Back]);
            assert_eq!(state.location().to_string(), list);
            assert_eq!(state.draft(), "");
        }
    }
    let mut state = world.open(&list);
    run(
        &mut state,
        [write("hi"), say(Address::New(context(PSYOPS)), "hi")],
    );
    let post = posts(&state).remove(0);
    let refused = Heard::Refused(Trouble::NotSent(silence()));
    hear(&mut state, &post, [refused]);
    assert_eq!(state.draft(), "hi");
    assert!(state.new_trouble().is_some());
}

#[test]
fn decisions_go_out_together_once_every_call_is_chosen() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let decide = Focus::View(InView::Decide);
    let offer = |state: &State| state.place(&decide).role.click().cloned().unwrap();
    let some = |text: &str| Err(Refusal::Unfinished(text.to_owned()));
    assert_eq!(offer(&state), some("0 of 2 chosen"));
    let choose = |call, choice| Command::Choose(waiting(), call, choice);
    run(
        &mut state,
        [
            choose(main, Choice::Approve),
            choose(main, Choice::Always(true)),
        ],
    );
    assert_eq!(offer(&state), some("1 of 2 chosen"));
    let undecided = state.control(&Focus::View(InView::Undecided)).unwrap();
    assert_eq!(undecided.label, "Survey still waits for your choices");
    let Some(Ok(to)) = undecided.role.click().cloned() else {
        panic!("{undecided:?}");
    };
    world.run(&mut state, to);
    run(
        &mut state,
        [
            choose(side, Choice::Deny),
            Command::Write(Field::Note(side), "not now".into()),
        ],
    );
    let Ok(Command::Decide(session, decided)) = offer(&state) else {
        panic!("{:?}", offer(&state));
    };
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
    let half = Command::Decide(session, decided[..1].to_vec());
    assert_eq!(state.check(&half), Err(Refusal::NotThere));
    run(&mut state, [Command::Decide(session, decided.clone())]);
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

#[test]
fn calls_that_another_client_decided_stop_asking_and_take_their_choices_along() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let choose = |call, choice| Command::Choose(waiting(), call, choice);
    run(
        &mut state,
        [choose(main, Choice::Approve), choose(side, Choice::Approve)],
    );
    let decided = state.shown_chat().unwrap().decisions().unwrap();
    run(&mut state, [Command::Decide(waiting(), decided)]);
    let post = posts(&state).remove(0);
    let refused = Trouble::Failed(refusal(409, "nothing waits for a decision"));
    hear(&mut state, &post, [Heard::Refused(refused)]);
    let chat = state.shown_chat().unwrap();
    assert_eq!(
        chat.chosen(main).approves,
        Some(true),
        "kept until it is known"
    );
    assert_eq!(
        chat.trouble().unwrap().to_string(),
        "nothing waits for a decision"
    );
    world.chats.borrow_mut().held(waiting()).pending.remove(0);
    world.settle(&mut state);
    let chat = state.shown_chat().unwrap();
    assert_eq!(chat.chosen(main).approves, None);
    assert_eq!(chat.chosen(side).approves, Some(true));
    let gone = state.control(&Focus::View(InView::Verdict(main)));
    assert_eq!(gone, None);
    assert_eq!(chat.decisions().unwrap().len(), 1);
}

#[test]
fn a_session_that_waits_for_decisions_is_told_of_once() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let said = "2 calls wait for decisions: start_subagent (main agent), extract (Survey), in \
                \u{201c}Hello?\u{201d}";
    assert_eq!(state.take_news(), [said]);
    let key = NoticeKey::Waits(waiting());
    assert_eq!(state.notices().get(&key).unwrap().text, said);
    let path = state.notices().get(&key).unwrap().to.to_string();
    assert_eq!(path, chat_path(waiting()));
    world.run(&mut state, Command::Reload);
    assert_eq!(state.take_news(), [""; 0]);
    world.run(&mut state, Command::Dismiss(key.clone()));
    world.run(&mut state, Command::Reload);
    assert!(state.notices().is_empty(), "it was taken away");
    world.chats.borrow_mut().held(waiting()).pending.remove(0);
    world.run(&mut state, Command::Reload);
    let notice = state.notices().get(&key).unwrap();
    assert_eq!(
        notice.text,
        "extract (Survey) waits for a decision, in \u{201c}Hello?\u{201d}"
    );
    let side = format!("{}?agent={}", chat_path(waiting()), paused());
    assert_eq!(notice.to.to_string(), side);
    world.chats.borrow_mut().held(waiting()).pending.clear();
    world.run(&mut state, Command::Reload);
    assert!(state.notices().is_empty());
}

#[test]
fn the_keys_of_the_composer_send_queue_interrupt_and_stop() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    state.focus_is(Focus::View(InView::Message));
    let command = Modifiers {
        control: true,
        ..Modifiers::NONE
    };
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    assert!(matches!(
        press(&state, Key::Enter, Modifiers::NONE),
        Some(Err(Refusal::Unfinished(_)))
    ));
    assert_eq!(press(&state, Key::Escape, Modifiers::NONE), None);
    run(&mut state, [write("go")]);
    let plain = Some(Ok(say(here(quiet()), "go")));
    assert_eq!(press(&state, Key::Enter, Modifiers::NONE), plain);
    assert_eq!(press(&state, Key::Enter, command), plain);
    assert_eq!(press(&state, Key::Enter, shift), None, "a new line");
    let held = Press {
        repeated: true,
        ..Press::from(Key::Enter)
    };
    let place = state.place(state.focus());
    assert_eq!(route(&held, &place, &state.shortcuts()), None);

    let mut state = answering(&world);
    state.focus_is(Focus::View(InView::Message));
    run(&mut state, [write("next")]);
    assert_eq!(
        press(&state, Key::Enter, Modifiers::NONE),
        Some(Ok(say(here(quiet()), "next")))
    );
    let urgent = Command::Say(here(quiet()), message("next").interrupting());
    assert_eq!(press(&state, Key::Enter, command), Some(Ok(urgent)));
    run(&mut state, [Command::ShowHelp]);
    let close = press(&state, Key::Escape, Modifiers::NONE);
    assert_eq!(close, Some(Ok(Command::Close)), "the dialog first");
}

#[test]
fn a_sub_agent_that_has_ended_takes_no_message() {
    let world = World::new();
    let state = world.open(&format!("{}?agent={}", chat_path(quiet()), agent()));
    assert_eq!(said(&state, quiet(), Some(agent())), "survey|surveyed");
    let to = Command::Say(here(quiet()), message("more").to(Some(agent())));
    assert_eq!(state.check(&to), Err(Refusal::Ended));
    let open = Command::Say(here(waiting()), message("more").to(Some(paused())));
    let mut state = world.open(&chat_path(waiting()));
    assert_eq!(state.check(&open), Ok(()));
    let unknown = Command::Say(here(waiting()), message("more").to(Some(agent())));
    assert_eq!(state.check(&unknown), Err(Refusal::NotThere));
    run(&mut state, [open]);
}

#[test]
fn an_answer_is_saved_once_the_service_says_so() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let begin = Command::Begin(Task::SaveAnswer(1));
    assert_eq!(
        state.check(&Command::Begin(Task::SaveAnswer(9))),
        Err(Refusal::NotThere)
    );
    run(
        &mut state,
        [begin, Command::Write(Field::Name, " ghosts.md ".into())],
    );
    let save = state.dialog().unwrap().command(state.zone()).unwrap();
    let Command::Change(Change::SaveAnswer { name, seq, .. }) = &save else {
        panic!("{save:?}");
    };
    assert_eq!((name.as_deref(), *seq), (Some("ghosts.md"), 1));
    assert_eq!(world.run(&mut state, save), ["Saved item 2."]);
    assert!(state.dialog().is_none());
    assert!(state.shown_chat().unwrap().saved_as(1).is_some());
    let opener = Focus::View(InView::SaveAnswer(1));
    assert_eq!(state.focus(), &opener);

    let keep = Focus::View(InView::Keep);
    let toggle = state.place(&keep).role.click().cloned().unwrap().unwrap();
    assert_eq!(world.run(&mut state, toggle), ["Saved the session."]);
    let thread = state.shown_chat().unwrap().thread().shown().unwrap();
    assert!(thread.session().is_saved);
}

#[test]
fn a_session_that_cannot_be_read_again_still_shows() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [Command::Reload]);
    state.settle_with(|request| Some(request.failed(silence())));
    let chat = state.shown_chat().unwrap();
    assert!(chat.stale().is_some() && chat.thread().shown().is_some());
    assert!(state.control(&Focus::View(InView::Reload)).is_some());
    world.run(&mut state, Command::Reload);
    assert!(state.shown_chat().unwrap().stale().is_none());
    let other: SessionId = mikoshi_fixture::chat::numbered(999).parse().unwrap();
    let state = world.open(&chat_path(other));
    assert!(state.shown_chat().unwrap().thread().error().is_some());
}
