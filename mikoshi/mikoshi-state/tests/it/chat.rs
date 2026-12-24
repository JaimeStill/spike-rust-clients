//! Chat as a state: what is sent, what is heard, and what becomes of what a person wrote.

use std::time::Duration;

use crate::support::Frame;
use crate::support::chat::{
    act, agent, calls, chat_path, committed, ended, happened, hear, here, message, parse, paused,
    plain, posts, quiet, refuse, said, say, text, the_events, took, waiting, waits,
};
use crate::support::states::{at, run};
use crate::support::{PSYOPS, TOUR, World, context, gave_up, gone, refusal, silence};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::chat::{Decided, Decision};
use mikoshi_domain::contexts::Name;
use mikoshi_domain::events::Happening;
use mikoshi_domain::id::SessionId;
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE as SHARE_ID;
use mikoshi_fixture::chat::{self as fixture, answered, asked, numbered, queued, turn};
use mikoshi_state::chat::Standing;
use mikoshi_state::command::{Address, Change, Choice, Command, Field, NoticeKey, Refusal, Task};
use mikoshi_state::focus::{Act, Focus, InView};
use mikoshi_state::kit::controls::{Key, Modifiers, Press, route};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Request, Source, Trouble, Wait};
use mikoshi_state::state::{Event, Start, State};
use mikoshi_state::view::View;

fn write(text: &str) -> Command {
    Command::Write(Field::Message, text.to_owned())
}

fn failed() -> Heard {
    Heard::Refused(Trouble::Failed(silence()))
}

/// What a key means in the message being written, where the focus is.
fn press(state: &State, key: Key, modifiers: Modifiers) -> Option<Result<Command, Refusal>> {
    let press = Press {
        modifiers,
        ..Press::from(key)
    };
    let message = Focus::View(InView::Message);
    route(&press, &state.place(&message), &state.shortcuts())
}

/// The text that waits in the queue of the session that shows.
fn queue(state: &State) -> Vec<String> {
    let queued = state.shown_chat().and_then(|chat| chat.thread().shown());
    let queued = queued.map(|thread| thread.queued()).unwrap_or_default();
    let texts = queued.iter().flatten().map(|it| it.message.text.clone());
    texts.collect()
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
        [Command::Open(Location::read(&chat_path(plain())))],
    );
    world.settle(&mut state);
    assert_eq!(state.told(), ["Renamed tour to theirs."]);
    run(&mut state, [say(here(plain()), "also")]);
    let second = posts(&state).remove(1);
    hear(&mut state, &second, [Heard::Started, took(62, "also")]);
    for (listen, word) in [(&second, "a "), (&first, "three"), (&second, "b")] {
        hear(&mut state, listen, [text(None, word)]);
    }
    assert!(said(&state, plain(), None).ends_with("also|a b"));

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

/// Someone who is typing the next message as the first comes back doesn't look at it: their next key, and Enter, are
/// meant for what they type.
#[test]
fn a_message_that_comes_back_while_another_is_typed_lies_beside_it_and_is_not_sent_with_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(
        &mut state,
        [write("first"), say(here(quiet()), "first"), write("sec")],
    );
    assert_eq!(state.sent_to(here(quiet())), Some(&message("first")));
    assert_eq!(
        state.check(&say(here(quiet()), "sec")),
        Err(Refusal::Sending)
    );
    refuse(&mut state, "too long");
    assert_eq!(state.draft(), "sec", "what is typed isn't touched");
    assert_eq!(state.returned(), None);
    assert_eq!(
        unsent(&state),
        [("first".to_owned(), "Too long".to_owned())]
    );
    world.settle(&mut state);
    assert_eq!(posts(&state), [], "it isn't sent again by itself");
    run(&mut state, [write("second"), say(here(quiet()), "second")]);
    let sent = posts(&state).remove(0).source;
    assert_eq!(sent, Source::Message(here(quiet()), message("second")));
    assert_eq!(unsent(&state).len(), 1, "it stays until the person says");
}

/// What lies beside the draft that shows, with why.
fn unsent(state: &State) -> Vec<(String, String)> {
    let unsent = state.unsent().filter(|it| !it.is_discarded());
    let said = unsent.map(|it| (it.text().to_owned(), it.trouble().of_message()));
    said.collect()
}

/// Sends each of these, which is refused while `typed` is being written.
fn refused(state: &mut State, texts: &[&str], typed: &str) {
    for text in texts {
        run(state, [write(text), say(here(quiet()), text), write(typed)]);
        refuse(state, "no");
    }
}

/// Lets a person see what came back.
fn passes(world: &World, state: &mut State) {
    let waits = state.waits_for().into_iter();
    let pauses = waits.filter(|it| matches!(it.request, Request::Pause(_)));
    for pause in pauses.collect::<Vec<_>>() {
        world.give(state, &pause);
    }
}

#[test]
fn a_message_that_lies_apart_is_sent_again_alone_taken_into_the_draft_or_discarded() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    refused(&mut state, &["a", "b", "c"], "typed");
    // The service's own words, begun as a sentence.
    let why = || "No".to_owned();
    let all = ["a", "b", "c"].map(|text| (text.to_owned(), why()));
    assert_eq!(unsent(&state), all, "in the order they were sent");
    // The second press of a double click on the button that sent it finds it there again.
    let again = act(&state, 2, Act::Again);
    assert_eq!(again, Err(Refusal::CameBack));
    passes(&world, &mut state);

    let mut sent = state.clone();
    let again = act(&sent, 1, Act::Again).unwrap();
    run(&mut sent, [again.clone()]);
    let post = posts(&sent).remove(0).source;
    assert_eq!(post, Source::Message(here(quiet()), message("b")));
    assert_eq!(sent.draft(), "typed");
    assert_eq!(sent.run(again), Err(Refusal::NotThere), "pressed twice");
    passes(&world, &mut sent);
    assert_eq!(act(&sent, 0, Act::Again), Err(Refusal::Sending));
    refuse(&mut sent, "no");
    let texts: Vec<_> = unsent(&sent).into_iter().map(|(text, _)| text).collect();
    assert_eq!(texts, ["a", "c", "b"]);

    let mut edited = state.clone();
    let edit = act(&edited, 1, Act::Edit).unwrap();
    run(&mut edited, [edit]);
    assert_eq!(edited.draft(), "b\n\ntyped");
    assert_eq!(edited.returned().unwrap().to_string(), "no");
    assert_eq!(unsent(&edited).len(), 2);
    passes(&world, &mut edited);
    let edit = act(&edited, 1, Act::Edit).unwrap();
    run(&mut edited, [edit]);
    passes(&world, &mut edited);
    run(&mut edited, [say(here(quiet()), "c\n\nb\n\ntyped")]);
    assert_eq!((edited.draft(), edited.returned()), ("", None));

    let discard = act(&state, 0, Act::Discard).unwrap();
    run(&mut state, [discard]);
    assert_eq!(unsent(&state), all[1..]);
    assert_eq!(state.draft(), "typed");
}

/// Once a button took a message out of its place, others stand there, and the focus is elsewhere. So a second press at once
/// is for none of them, nor for what is being written, until the person has changed that.
#[test]
fn right_after_a_button_of_an_unsent_message_no_other_acts_and_the_draft_is_not_sent() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    refused(&mut state, &["a", "b", "c"], "typed");
    passes(&world, &mut state);
    let discard = act(&state, 0, Act::Discard).unwrap();
    run(&mut state, [discard]);
    assert!(act(&state, 1, Act::Discard).is_ok(), "nothing has moved");
    for (first, draft) in [(Act::Again, "typed"), (Act::Edit, "b\n\ntyped")] {
        let mut state = state.clone();
        let command = act(&state, 1, first).unwrap();
        run(&mut state, [command]);
        assert_eq!(state.draft(), draft);
        if first == Act::Again {
            // The lane is free at once.
            let post = posts(&state).remove(0);
            hear(&mut state, &post, [Heard::Started]);
        }
        let left = state.unsent().position(|it| it.text() == "c").unwrap();
        for second in [Act::Again, Act::Edit, Act::Copy, Act::Discard] {
            let refused = act(&state, left, second);
            assert_eq!(refused, Err(Refusal::JustMoved), "{first:?}, {second:?}");
        }
        let send = |text: &str| say(here(quiet()), text);
        assert_eq!(state.check(&send(draft)), Err(Refusal::JustMoved));
        assert_eq!(state.check(&send("changed")), Ok(()));
        passes(&world, &mut state);
        assert_eq!(state.check(&send(draft)), Ok(()));
        assert!(act(&state, left, Act::Again).is_ok());
    }
}

/// What came back and was cleared can be put back by an undo, so another that comes back lies beside it.
#[test]
fn a_message_that_comes_back_to_a_draft_that_was_cleared_lies_beside_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    refused(&mut state, &["b"], "a");
    run(&mut state, [say(here(quiet()), "a")]);
    refuse(&mut state, "not this");
    run(&mut state, [write("")]);
    passes(&world, &mut state);
    let again = act(&state, 0, Act::Again).unwrap();
    run(&mut state, [again]);
    refuse(&mut state, "nor this");
    assert_eq!(state.draft(), "");
    assert_eq!(unsent(&state), [("b".to_owned(), "Nor this".to_owned())]);
    run(&mut state, [write("a")]);
    assert_eq!(state.returned().unwrap().of_message(), "Not this");
}

fn discarded(state: &State) -> Vec<&str> {
    let unsent = state.unsent().filter(|it| it.is_discarded());
    unsent.map(|it| it.text()).collect()
}

/// It keeps its place, does nothing there, and is put back as it was. It is gone once the person sends anything, from
/// there or as it lies, or goes elsewhere; their own draft and what else wasn't sent stay.
#[test]
fn a_discarded_message_can_be_put_back_until_the_person_goes_on() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    refused(&mut state, &["a", "b"], "typed");
    passes(&world, &mut state);
    let before = state.clone();
    let discard = act(&state, 0, Act::Discard).unwrap();
    run(&mut state, [discard.clone()]);
    assert_eq!(discarded(&state), ["a"]);
    let id = state.unsent().next().unwrap().id();
    for command in [
        discard,
        Command::SendAgain(id),
        Command::EditUnsent(id),
        Command::CopyUnsent(id),
        Command::SendAnew(id),
    ] {
        assert_eq!(
            state.run(command.clone()),
            Err(Refusal::NotThere),
            "{command:?}"
        );
    }
    let back = act(&state, 0, Act::PutBack).unwrap();
    let mut put = state.clone();
    run(&mut put, [back.clone()]);
    assert_eq!(put.run(back), Err(Refusal::NotThere));
    assert_eq!(unsent(&put), unsent(&before));
    // Its button is under the press that put it back.
    assert_eq!(act(&put, 0, Act::Again), Err(Refusal::CameBack));
    passes(&world, &mut put);
    assert!(act(&put, 0, Act::Again).is_ok());

    let next = act(&state, 1, Act::Again).unwrap();
    let side = Location::read(&format!("{}?agent={}", chat_path(quiet()), agent()));
    for (command, is_kept) in [
        (say(here(quiet()), "typed"), false),
        (next, false),
        (Command::Open(Location::HOME), false),
        (Command::Open(side), true),
        (Command::Reload, true),
        (write("typed on"), true),
    ] {
        let mut gone = state.clone();
        run(&mut gone, [command.clone()]);
        run(
            &mut gone,
            [Command::Open(Location::read(&chat_path(quiet())))],
        );
        let left: &[&str] = if is_kept { &["a"] } else { &[] };
        assert_eq!(discarded(&gone), left, "{command:?}");
    }
}

/// One that is seen to arrive while it is discarded is told to have as it is put back, and isn't there to be sent twice.
#[test]
fn a_discarded_message_that_arrived_meanwhile_is_not_put_back() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(
        &mut state,
        [write("m"), say(here(quiet()), "m"), write("more")],
    );
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [failed()]);
    let discard = act(&state, 0, Act::Discard).unwrap();
    run(&mut state, [discard]);
    let turn = turn(3, &[asked("m")]);
    world.keeps(quiet(), |held| held.turns.push(turn));
    world.settle(&mut state);
    let _ = state.told();
    assert_eq!(discarded(&state), ["m"], "nothing moves by itself");
    let back = act(&state, 0, Act::PutBack).unwrap();
    run(&mut state, [back]);
    assert_eq!(state.unsent().count(), 0);
    let told = "Your message did arrive, in \u{201c}Who was there?\u{201d}.";
    assert_eq!(state.told(), [told]);
}

/// Sent as it is, it waits its turn: the answer that it was to interrupt is over, and calls may wait by now.
#[test]
fn a_message_that_was_to_interrupt_interrupts_nothing_when_it_is_sent_again() {
    let world = World::new();
    let mut state = answering(&world);
    let urgent = Command::Say(here(quiet()), message("now").interrupting());
    run(&mut state, [write("now"), urgent, write("more")]);
    refuse(&mut state, "no");
    passes(&world, &mut state);
    let again = act(&state, 0, Act::Again).unwrap();
    run(&mut state, [again]);
    let post = posts(&state).pop().unwrap().source;
    assert_eq!(post, Source::Message(here(quiet()), message("now")));
}

/// Beside the draft it is as it would be in it: the list stays for it, a notice tells of its doubt, and a delete says that
/// it goes too.
#[test]
fn what_lies_apart_is_kept_as_a_draft_is() {
    let world = World::new();
    let list = format!("{}/chat", at(PSYOPS));
    let address = Address::New(context(PSYOPS));
    let mut state = world.open(&list);
    run(&mut state, [write("a"), say(address, "a"), write("b")]);
    let post = posts(&state).remove(0);
    let lost = Heard::Refused(Trouble::NotMade(silence()));
    hear(&mut state, &post, [lost]);
    run(&mut state, [write("")]);
    world.settle(&mut state);
    run(&mut state, [Command::Begin(Task::DeleteContext)]);
    let removal = state.removal().unwrap();
    assert!(removal.unsent().is_some(), "{removal}");
    run(&mut state, [Command::Close]);
    world.run(&mut state, Command::Open(Location::HOME));
    world.run(&mut state, Command::Back);
    assert_eq!(unsent(&state).len(), 1);
    // Once the context is gone it can be copied from here, and go nowhere.
    let events = the_events(&state);
    let id = context(PSYOPS);
    world.store.contexts.delete(&id.to_string(), 1).unwrap();
    hear(
        &mut state,
        &events,
        [happened(Happening::ContextDeleted(id))],
    );
    world.settle(&mut state);
    assert!(matches!(state.view(), View::Sessions(_)));
    assert_eq!(unsent(&state).len(), 1);
    assert_eq!(act(&state, 0, Act::Again), Err(Refusal::CutOff));
    assert!(act(&state, 0, Act::Edit).is_ok());
}

/// What the service answers once a session went by age, or with its context.
fn deleted(world: &World, state: &mut State) {
    state.settle_with(|request| {
        let is_session = matches!(request, Request::Session(..) | Request::Subagent(..));
        is_session.then(|| request.failed(gone()))
    });
    world.settle(state);
}

/// Quiet's main side and its sub-agent's, both written in, and gone when the person comes back.
fn written_in_and_deleted(world: &World) -> State {
    let side = format!("{}?agent={}", chat_path(quiet()), agent());
    let mut state = world.open(&side);
    run(&mut state, [write("to the side")]);
    let main = Command::Open(Location::read(&chat_path(quiet())));
    world.run(&mut state, main.clone());
    run(&mut state, [write("mine"), Command::Open(Location::HOME)]);
    world.settle(&mut state);
    let _ = state.told();
    run(&mut state, [main]);
    deleted(world, &mut state);
    state
}

#[test]
fn what_was_written_in_a_session_that_is_gone_shows_where_it_was_until_the_person_says() {
    let world = World::new();
    let mut state = written_in_and_deleted(&world);
    let why = "The session is gone, so this wasn't sent.";
    let whom = [0, 1].map(|of| state.unsent().nth(of).unwrap().addressee());
    assert_eq!(whom, [Some("the sub-agent Survey".to_owned()), None]);
    let labels = [0, 1].map(|of| {
        let id = state.unsent().nth(of).unwrap().id();
        let anew = state.control(&Focus::View(InView::Unsent(id, Act::Anew)));
        anew.unwrap().label
    });
    let expected = [
        "Send to the main agent in a new session",
        "Send in a new session",
    ];
    assert_eq!(labels, expected);
    let both = [("to the side", why), ("mine", why)];
    let both = both.map(|(text, why)| (text.to_owned(), why.to_owned()));
    assert_eq!(unsent(&state), both);
    let kept = "A chat session is gone. What you wrote there is kept where it was.";
    assert_eq!(state.told(), [kept]);
    assert_eq!(state.draft(), "");
    assert_eq!(state.control(&Focus::View(InView::Message)), None);
    // It can't go to who isn't there.
    let id = state.unsent().next().unwrap().id();
    for command in [Command::SendAgain(id), Command::EditUnsent(id)] {
        assert_eq!(state.run(command), Err(Refusal::NotThere));
    }
    let copy = act(&state, 1, Act::Copy).unwrap();
    run(&mut state, [copy]);
    assert_eq!(state.events(), [Event::CopyWanted("mine".to_owned())]);
    // Read again, it is told no more, and is there still.
    run(&mut state, [Command::Reload]);
    deleted(&world, &mut state);
    assert_eq!((unsent(&state), state.told()), (both.to_vec(), vec![]));
    let discard = act(&state, 1, Act::Discard).unwrap();
    run(&mut state, [discard]);
    let back = act(&state, 1, Act::PutBack).unwrap();
    run(&mut state, [back]);
    assert_eq!(unsent(&state), both, "here too it can be put back");
    let discard = act(&state, 1, Act::Discard).unwrap();
    run(&mut state, [discard, Command::Open(Location::HOME)]);
    let key = NoticeKey::Unsent(quiet(), None);
    let notice = state.notices().get(&key).unwrap().clone();
    assert_eq!(notice.text, kept);
    run(&mut state, [Command::Open(notice.to)]);
    assert_eq!(state.notices().get(&key), None);
    assert_eq!(unsent(&state), both[..1]);
    run(
        &mut state,
        [Command::Open(Location::HOME), Command::Dismiss(key.clone())],
    );
    run(&mut state, [Command::Back, Command::Forward]);
    assert_eq!(state.notices().get(&key), None, "the person has seen it");
}

#[test]
fn what_was_written_in_a_session_that_is_gone_is_sent_as_a_new_one() {
    let world = World::new();
    let mut state = written_in_and_deleted(&world);
    let anew = act(&state, 0, Act::Anew).unwrap();
    run(&mut state, [anew.clone()]);
    assert_eq!(state.run(anew), Err(Refusal::NotThere), "pressed twice");
    // It goes as any first message does.
    let address = Address::New(context(PSYOPS));
    assert!(matches!(state.view(), View::Sessions(_)));
    assert_eq!(state.sent_to(address), Some(&message("to the side")));
    let key = NoticeKey::Unsent(quiet(), None);
    assert!(state.notices().get(&key).is_some(), "the other one is left");
    let post = posts(&state).remove(0);
    let mut refused = state.clone();
    let lost = Heard::Refused(Trouble::NotMade(silence()));
    hear(&mut refused, &post, [lost]);
    assert_eq!(refused.draft(), "to the side");
    let made = fixture::session(&numbered(900)).replace(SHARE_ID, &context(PSYOPS).to_string());
    hear(&mut state, &post, [Heard::Made(parse(&made))]);
    let chat = state.shown_chat().unwrap();
    assert_eq!(chat.id().to_string(), numbered(900));
}

/// The lane is free as soon as the session is made, so a second press at once could start another.
#[test]
fn right_after_a_message_is_sent_as_a_new_session_no_other_is() {
    let world = World::new();
    let mut state = written_in_and_deleted(&world);
    let list = Location::Sessions(context(PSYOPS));
    let gone = Command::Open(Location::read(&chat_path(quiet())));
    run(
        &mut state,
        [Command::Open(list), write("half a"), gone.clone()],
    );
    deleted(&world, &mut state);
    let anew = act(&state, 0, Act::Anew).unwrap();
    run(&mut state, [anew]);
    let post = posts(&state).remove(0);
    let made = fixture::session(&numbered(900)).replace(SHARE_ID, &context(PSYOPS).to_string());
    let made = parse::<mikoshi_domain::chat::Session>(&made);
    let new = Address::Session(context(PSYOPS), made.id);
    hear(&mut state, &post, [Heard::Made(made), Heard::Started]);
    assert_eq!(state.draft(), "half a", "it goes along");
    assert_eq!(state.check(&say(new, "half a")), Err(Refusal::JustMoved));
    run(&mut state, [gone]);
    assert_eq!(act(&state, 0, Act::Anew), Err(Refusal::JustMoved));
    passes(&world, &mut state);
    assert!(act(&state, 0, Act::Anew).is_ok());
}

/// It came back as its session was found gone, under a press that was meant for the send before.
#[test]
fn a_message_that_has_only_just_come_back_is_not_sent_as_a_new_session() {
    let world = World::new();
    for typed in ["", "more"] {
        let mut state = world.open(&chat_path(quiet()));
        run(
            &mut state,
            [write("m"), say(here(quiet()), "m"), write(typed)],
        );
        let post = posts(&state).remove(0);
        let lost = Heard::Refused(Trouble::Failed(gone()));
        hear(&mut state, &post, [lost]);
        run(&mut state, [Command::Reload]);
        state.settle_with(|request| match request {
            Request::Session(..) => Some(request.failed(gone())),
            _ => None,
        });
        assert_eq!(unsent(&state)[0].0, "m");
        assert_eq!(act(&state, 0, Act::Anew), Err(Refusal::CameBack), "{typed}");
        assert!(act(&state, 0, Act::Copy).is_ok());
        passes(&world, &mut state);
        assert!(act(&state, 0, Act::Anew).is_ok());
    }
}

/// Once its session was read before, a sub-agent has a name. A session that is there after all has its drafts again, with
/// nothing told of them.
#[test]
fn what_was_written_to_a_sub_agent_says_so_and_is_its_draft_again_if_the_session_is_back() {
    let world = World::new();
    let side = Location::read(&format!("{}?agent={}", chat_path(waiting()), paused()));
    let main = Location::read(&chat_path(waiting()));
    let mut state = world.open(&chat_path(waiting()));
    run(&mut state, [write("mine"), Command::Open(side.clone())]);
    world.settle(&mut state);
    let to_them = Command::Say(here(waiting()), message("first").to(Some(paused())));
    run(&mut state, [write("first"), to_them, write("to the side")]);
    refuse(&mut state, "no");
    run(&mut state, [Command::Reload]);
    deleted(&world, &mut state);
    let whom: Vec<_> = state
        .unsent()
        .map(|it| (it.text(), it.addressee()))
        .collect();
    let thread = world.open(&chat_path(waiting()));
    let thread = thread.shown_chat().unwrap().thread().shown().unwrap();
    let name = thread.worker(paused()).unwrap().subagent().name.clone();
    let named = Some(format!("the sub-agent {}", name.unwrap()));
    let expected = [
        ("first", named.clone()),
        ("mine", None),
        ("to the side", named),
    ];
    assert_eq!(whom, expected);
    run(&mut state, [Command::Open(main), Command::Reload]);
    world.settle(&mut state);
    assert_eq!((state.unsent().count(), state.draft()), (0, "mine"));
    assert_eq!(state.returned(), None);
    run(&mut state, [Command::Open(side)]);
    assert_eq!(state.draft(), "to the side");
    assert_eq!(unsent(&state), [("first".to_owned(), "No".to_owned())]);
}

/// The notice of a doubt leads to the side it was written on. Once the session is gone there is one for all of them.
#[test]
fn the_notice_of_a_doubt_goes_with_its_session() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let mine = || say(here(quiet()), "m");
    run(&mut state, [write("m"), mine(), write("more")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [failed()]);
    let side = Location::read(&format!("{}?agent={}", chat_path(quiet()), agent()));
    let key = NoticeKey::Unsent(quiet(), None);
    // Nothing else is written there that could take the notice along.
    run(&mut state, [write(""), Command::Open(side.clone())]);
    assert!(state.notices().get(&key).is_some());
    deleted(&world, &mut state);
    assert_eq!(state.notices().get(&key), None, "it shows here");
}

/// With its context, a session goes for good: its words can be copied, and there is nowhere to send them.
#[test]
fn what_was_written_in_a_session_that_went_with_its_context_can_be_copied() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [write("mine"), Command::Reload]);
    state.settle_with(|request| Some(request.failed(gone())));
    assert_eq!(unsent(&state).len(), 1);
    assert_eq!(act(&state, 0, Act::Anew), Err(Refusal::CutOff));
    assert!(act(&state, 0, Act::Copy).is_ok());
}

/// Of two that the person took into one draft, one was refused and the other is seen to have arrived. That one is told of.
#[test]
fn a_draft_of_several_says_that_one_of_them_arrived_rather_than_that_another_was_refused() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(
        &mut state,
        [write("m"), say(here(quiet()), "m"), write("x")],
    );
    let post = posts(&state).remove(0);
    let turn = turn(3, &[asked("m")]);
    world.keeps(quiet(), |held| held.turns.push(turn));
    hear(&mut state, &post, [failed()]);
    run(&mut state, [say(here(quiet()), "x")]);
    refuse(&mut state, "no");
    let edit = act(&state, 0, Act::Edit).unwrap();
    run(&mut state, [edit, write("my m\n\nx")]);
    assert!(state.returned().unwrap().may_be_done());
    world.settle(&mut state);
    assert_eq!(state.draft(), "my m\n\nx");
    assert_eq!(state.returned(), Some(&Trouble::Arrived));
}

/// Its doubt is told with it, though no read can end it any more, and what comes while another view shows is told there.
#[test]
fn a_message_in_doubt_in_a_session_that_is_gone_says_so_wherever_the_person_is() {
    let world = World::new();
    let mut state = in_doubt(&world);
    run(&mut state, [Command::Open(Location::HOME)]);
    let reads = std::cell::Cell::new(0);
    state.settle_with(|request| {
        let is_session = matches!(request, Request::Session(..));
        reads.set(reads.get() + usize::from(is_session));
        is_session.then(|| request.failed(gone()))
    });
    assert_eq!(reads.get(), 1, "there is nothing left to look for");
    world.settle(&mut state);
    let key = NoticeKey::Unsent(quiet(), None);
    let notice = state.notices().get(&key).unwrap().clone();
    assert!(notice.text.contains("is gone"), "{notice:?}");
    run(&mut state, [Command::Open(notice.to)]);
    let [(text, why)] = &unsent(&state)[..] else {
        panic!("{:?}", unsent(&state));
    };
    assert_eq!(text, "m");
    assert!(why.starts_with("No answer came"), "{why}");
    let id = state.unsent().next().unwrap().id();
    let button = state.control(&Focus::View(InView::Unsent(id, Act::Anew)));
    let label = "Send in a new session, though it may have arrived";
    assert_eq!(button.unwrap().label, label);
    // It is there after all, and so is whom it was for.
    world.settle(&mut state);
    assert!(state.unsent().all(|it| !it.is_homeless()));
    assert!(act(&state, 0, Act::Edit).is_ok());
}

/// Two of the same words are lost, and what an agent has by then can be either.
#[test]
fn the_same_words_sent_after_a_message_in_doubt_are_no_sign_of_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let lose = |state: &mut State| {
        run(state, [write("go"), say(here(quiet()), "go"), write("x")]);
        let post = posts(state).remove(0);
        hear(state, &post, [failed()]);
        world.settle(state);
    };
    lose(&mut state);
    let label = |state: &State| {
        let id = state.unsent().next().unwrap().id();
        let button = state.control(&Focus::View(InView::Unsent(id, Act::Again)));
        button.unwrap().label
    };
    assert_eq!(label(&state), "Send again, though it may have arrived");
    lose(&mut state);
    let arrives = |state: &mut State, seq| {
        let turn = turn(seq, &[asked("go")]);
        world.keeps(quiet(), |held| held.turns.push(turn));
        world.run(state, Command::Reload);
    };
    arrives(&mut state, 3);
    assert_eq!(unsent(&state).len(), 2, "that may be either");
    // One that is known not to have arrived counts no more.
    let mut refused = state.clone();
    run(
        &mut refused,
        [write("go"), say(here(quiet()), "go"), write("x")],
    );
    refuse(&mut refused, "no");
    world.settle(&mut refused);
    assert_eq!(unsent(&refused).len(), 3);
    arrives(&mut state, 4);
    assert_eq!(unsent(&state), [], "both are there");
    assert_eq!(state.draft(), "x");
    world.run(&mut refused, Command::Reload);
    let whys = unsent(&refused).into_iter().map(|(_, why)| why);
    assert_eq!(whys.collect::<Vec<_>>(), ["No"]);
}

/// A doubt has its notice wherever it began, for as long as it lasts, and what is told last is how it stands.
#[test]
fn a_person_who_leaves_a_message_in_doubt_finds_a_notice_until_it_is_known() {
    let world = World::new();
    let mut state = in_doubt(&world);
    let told = |state: &mut State| {
        let events = state.events().into_iter();
        events.rev().find_map(|it| it.told()).unwrap_or_default()
    };
    let doubt = "No answer came, so it may have arrived: ";
    assert!(told(&mut state).starts_with(doubt));
    let key = NoticeKey::Unsent(quiet(), None);
    assert_eq!(
        state.notices().get(&key),
        None,
        "it is told beside the words"
    );
    let list = Location::read(&format!("{}/chat", at(PSYOPS)));
    run(&mut state, [Command::Open(list.clone())]);
    let notice = state.notices().get(&key).unwrap();
    assert!(notice.text.starts_with(doubt), "{notice:?}");
    let back = Command::Open(notice.to.clone());
    let mut gives_up = state.clone();
    run(
        &mut gives_up,
        [back.clone(), write(""), Command::Open(list)],
    );
    assert_eq!(
        gives_up.notices().get(&key),
        None,
        "nothing is there to send"
    );
    let mut returns = state.clone();
    run(&mut returns, [back]);
    assert_eq!(returns.notices().get(&key), None);
    let mut changed = returns.clone();
    run(&mut changed, [write("my m")]);
    for (mut state, says) in [
        (state, "Your message did arrive, in "),
        (returns, "Your message did arrive, in "),
        (
            changed,
            "Your message did arrive. What is written here now wasn't sent, in ",
        ),
    ] {
        world.settle(&mut state);
        assert_eq!(state.notices().get(&key), None);
        let told = told(&mut state);
        assert!(told.starts_with(says), "{told}");
    }
}

/// The second press of a double click comes before a person can have read that the words are back.
#[test]
fn words_that_came_back_are_not_sent_by_a_press_at_once() {
    let world = World::new();
    let mut state = in_doubt(&world);
    let send = say(here(quiet()), "m");
    let urgent = Command::Say(here(quiet()), message("m").interrupting());
    for press in [&send, &urgent] {
        let before = state.clone();
        assert_eq!(state.run(press.clone()), Err(Refusal::CameBack));
        assert_eq!(state, before, "nothing is lost by it");
        let button = Focus::View(InView::Send);
        let offer = state.control(&button).unwrap().kind.click().cloned();
        assert_eq!(offer, Some(Err(Refusal::CameBack)));
    }
    // Words that they have changed are theirs, and go.
    let mut changed = state.clone();
    run(&mut changed, [write("m!"), say(here(quiet()), "m!")]);
    // Once they can have seen it, sending it again is their choice.
    let waits = state.waits_for().into_iter();
    let pauses = waits.filter(|it| it.request == Request::Pause(Duration::from_secs(1)));
    let pauses: Vec<_> = pauses.collect();
    assert_eq!(pauses.len(), 1);
    world.give(&mut state, &pauses[0]);
    run(&mut state, [send]);
    assert_eq!(posts(&state).len(), 1);
}

#[test]
fn a_message_with_no_answer_that_arrived_after_all_goes_from_beside_the_draft_again() {
    for arrives_at in 0..=4 {
        let world = World::new();
        let mut state = world.open(&chat_path(quiet()));
        run(
            &mut state,
            [write("again"), say(here(quiet()), "again"), write("more")],
        );
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [failed()]);
        assert_eq!(state.draft(), "more");
        assert_eq!(unsent(&state).len(), 1);
        let mut reads = 0;
        while let Some(wait) = state.waits_for().first().cloned() {
            if let Request::Session(..) = wait.request {
                if reads == arrives_at {
                    let turn = turn(3, &[asked("again")]);
                    world.keeps(quiet(), |held| held.turns.push(turn));
                }
                reads += 1;
            }
            world.give(&mut state, &wait);
        }
        let is_found = arrives_at < 4;
        assert_eq!(reads, if is_found { arrives_at + 1 } else { 4 });
        assert_eq!(state.draft(), "more", "{arrives_at}");
        assert_eq!(unsent(&state).is_empty(), is_found, "{arrives_at}");
    }
}

/// The doubt about a message belongs to the draft it came back to. What is sent from another one ends nothing of it.
#[test]
fn a_message_with_no_answer_stays_in_doubt_whatever_is_sent_from_another_draft() {
    let world = World::new();
    let main = chat_path(waiting());
    let side = format!("{main}?agent={}", paused());
    let go = |state: &mut State, to: &str| {
        run(state, [Command::Open(Location::read(to))]);
    };
    let mut state = world.open(&side);
    let to_side = Command::Say(here(waiting()), message("m").to(Some(paused())));
    run(&mut state, [write("m"), to_side]);
    let post = posts(&state).remove(0);
    // The service takes it, and nothing that it says after that arrives.
    let kept = queued(&numbered(70), "m");
    world.keeps(waiting(), |held| held.queued.push(kept));
    hear(&mut state, &post, [failed()]);
    state.settle_with(|request| Some(request.failed(silence())));
    assert_eq!(state.draft(), "m");
    assert!(state.returned().is_some());
    go(&mut state, &main);
    assert_eq!(state.returned(), None, "nothing came back to this draft");
    run(&mut state, [write("n"), say(here(waiting()), "n")]);
    let post = posts(&state).remove(0);
    let kept = queued(&numbered(71), "n");
    world.keeps(waiting(), |held| held.queued.push(kept));
    hear(&mut state, &post, [Heard::Queued(waits(71, "n"))]);
    world.settle(&mut state);
    assert_eq!(queue(&state), ["And then?", "m", "n"]);
    go(&mut state, &side);
    world.settle(&mut state);
    assert_eq!(state.draft(), "m", "the queue doesn't say for whom it is");
    assert!(state.returned().is_some_and(Trouble::may_be_done));
    // The sub-agent takes it.
    world.keeps(waiting(), |held| {
        held.queued.retain(|it| !it.contains(r#""m""#))
    });
    let told = |world: &World| {
        let mut chats = world.chats.borrow_mut();
        let mut workers = chats.workers.iter_mut();
        let (.., turns) = workers.find(|(id, ..)| *id == paused()).unwrap();
        turns.push(turn(9, &[asked("m")]));
    };
    told(&world);
    world.run(&mut state, Command::Reload);
    assert_eq!(
        state.draft(),
        "",
        "it arrived, and Enter would send it twice"
    );
    assert_eq!(state.returned(), None);
}

/// A state whose message "m" got no answer, though it arrived, and came back to the main draft.
fn in_doubt(world: &World) -> State {
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [write("m"), say(here(quiet()), "m")]);
    let post = posts(&state).remove(0);
    let turn = turn(3, &[asked("m")]);
    world.keeps(quiet(), |held| held.turns.push(turn));
    hear(&mut state, &post, [failed()]);
    state
}

#[test]
fn what_was_changed_of_a_message_that_arrived_stays_and_is_told() {
    let world = World::new();
    let mut state = in_doubt(&world);
    run(&mut state, [write("my m")]);
    world.settle(&mut state);
    assert_eq!(state.draft(), "my m", "the person's own words");
    assert_eq!(state.returned(), Some(&Trouble::Arrived));
    assert!(!Trouble::Arrived.may_be_done(), "nobody doubts it");
    run(&mut state, [say(here(quiet()), "my m")]);
    assert_eq!((state.draft(), state.returned()), ("", None));
}

#[test]
fn a_doubt_ends_once_the_draft_was_cleared_for_other_words_and_not_by_an_undo() {
    let world = World::new();
    let mut state = in_doubt(&world);
    run(&mut state, [write("")]);
    assert_eq!(state.returned(), None, "nothing is there to send twice");
    run(&mut state, [write("m")]);
    assert!(state.returned().is_some());
    run(&mut state, [write(""), write("x")]);
    assert_eq!(state.returned(), None);
    world.settle(&mut state);
    assert_eq!(state.draft(), "x");
}

/// Nothing is written there that could be taken for what wasn't sent. An undo puts the words back, and then that is told.
#[test]
fn a_message_that_arrives_after_its_draft_was_cleared_is_told_to_have_and_no_more() {
    let world = World::new();
    let mut state = in_doubt(&world);
    run(&mut state, [write("")]);
    let _ = state.told();
    world.settle(&mut state);
    let told = state.told();
    assert_eq!(told.len(), 1);
    assert!(
        told[0].starts_with("Your message did arrive, in "),
        "{told:?}"
    );
    run(&mut state, [write("m")]);
    assert_eq!(state.returned(), Some(&Trouble::Arrived));
}

#[test]
fn a_dismissed_notice_of_a_doubt_does_not_come_back_for_the_same_one() {
    let world = World::new();
    let mut state = in_doubt(&world);
    let key = NoticeKey::Unsent(quiet(), None);
    let list = Location::read(&format!("{}/chat", at(PSYOPS)));
    let here = Location::read(&chat_path(quiet()));
    let leave = |state: &mut State| {
        run(
            state,
            [Command::Open(here.clone()), Command::Open(list.clone())],
        );
        state.notices().get(&key).is_some()
    };
    assert!(leave(&mut state));
    run(&mut state, [Command::Dismiss(key.clone())]);
    assert!(!leave(&mut state), "the person has seen it");
    // Another one is news.
    run(&mut state, [Command::Open(here.clone())]);
    state.settle_with(|request| Some(request.failed(silence())));
    run(&mut state, [write("n"), say(self::here(quiet()), "n")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [failed()]);
    assert!(leave(&mut state));
}

#[test]
fn a_message_that_came_back_is_noticed_from_another_side_until_the_person_goes_there() {
    let world = World::new();
    let main = chat_path(waiting());
    let side = format!("{main}?agent={}", paused());
    let mut state = world.open(&side);
    let to_side = Command::Say(here(waiting()), message("m").to(Some(paused())));
    run(&mut state, [write("m"), to_side]);
    let post = posts(&state).remove(0);
    world.run(&mut state, Command::Open(Location::read(&main)));
    hear(&mut state, &post, [failed()]);
    let key = NoticeKey::Unsent(waiting(), Some(paused()));
    let notice = state.notices().get(&key).unwrap().clone();
    assert!(notice.text.contains("it may have arrived"), "{notice:?}");
    assert_eq!(state.returned(), None, "it isn't this side's");
    run(&mut state, [Command::Open(notice.to)]);
    assert_eq!(state.notices().get(&key), None);
    assert_eq!(state.draft(), "m");
    assert!(state.returned().is_some());
}

/// Its own turns alone tell whether an agent took a message.
#[test]
fn a_sub_agent_s_side_is_read_again_when_a_person_comes_back_to_it() {
    let world = World::new();
    let main = chat_path(waiting());
    let mut state = world.open(&format!("{main}?agent={}", paused()));
    world.run(&mut state, Command::Open(Location::read(&main)));
    let side = Location::read(&format!("{main}?agent={}", paused()));
    run(&mut state, [Command::Open(side)]);
    let mut reads = 0;
    while let Some(wait) = state.waits_for().first().cloned() {
        reads += usize::from(matches!(wait.request, Request::Subagent(..)));
        world.give(&mut state, &wait);
    }
    assert_eq!(reads, 1);
}

/// The sub-agent's draft still holds "go", and says that it is in doubt.
fn check_side_in_doubt(world: &World, state: &mut State) {
    let side = format!("{}?agent={}", chat_path(waiting()), paused());
    world.run(state, Command::Open(Location::read(&side)));
    assert_eq!(state.draft(), "go");
    assert!(state.returned().is_some_and(Trouble::may_be_done));
}

#[test]
fn words_that_an_agent_was_told_before_its_turns_were_read_are_no_sign_that_a_message_arrived() {
    let world = World::new();
    let side = format!("{}?agent={}", chat_path(waiting()), paused());
    let mut state = State::new(Start {
        location: Location::read(&side),
        ..Start::in_zone(Zone::UTC)
    });
    while let Some(wait) = state.waits_for().first().cloned() {
        if matches!(wait.request, Request::Subagent(..)) {
            break;
        }
        world.give(&mut state, &wait);
    }
    let to_side = Command::Say(here(waiting()), message("survey").to(Some(paused())));
    run(&mut state, [write("survey"), to_side]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [failed()]);
    world.settle(&mut state);
    assert_eq!(said(&state, waiting(), Some(paused())), "survey");
    assert_eq!(state.draft(), "survey", "it may not have arrived");
    assert!(state.returned().is_some_and(Trouble::may_be_done));
}

/// The service may be long in showing a message that arrived, and doesn't say for whom one waits. The first was given up,
/// so nothing here remembers a doubt about it, and still it is no sign of the second.
#[test]
fn a_message_that_was_given_up_is_no_sign_of_the_same_words_to_another_agent() {
    let world = World::new();
    let main = chat_path(waiting());
    let mut state = world.open(&main);
    run(&mut state, [write("go"), say(here(waiting()), "go")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [failed()]);
    world.settle(&mut state);
    run(&mut state, [write(""), write("x")]);
    let side = format!("{main}?agent={}", paused());
    world.run(&mut state, Command::Open(Location::read(&side)));
    let to_side = Command::Say(here(waiting()), message("go").to(Some(paused())));
    run(&mut state, [write("go"), to_side]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [failed()]);
    // The first shows now.
    let kept = queued(&numbered(70), "go");
    world.keeps(waiting(), |held| held.queued.push(kept));
    world.settle(&mut state);
    check_side_in_doubt(&world, &mut state);
}

/// The same with one agent: what it was told is counted by all that was sent to it, whatever became of the draft.
#[test]
fn a_message_that_was_given_up_is_no_sign_of_the_same_words_said_again() {
    let world = World::new();
    let mut state = world.open(&chat_path(plain()));
    let lose = |state: &mut State| {
        run(state, [write("go"), say(here(plain()), "go")]);
        let post = posts(state).remove(0);
        hear(state, &post, [failed()]);
        world.settle(state);
    };
    lose(&mut state);
    run(&mut state, [write(""), write("x"), write("")]);
    lose(&mut state);
    let show = |state: &mut State, seq| {
        let turn = turn(seq, &[asked("go")]);
        world.keeps(plain(), |held| held.turns.push(turn));
        world.run(state, Command::Open(Location::HOME));
        world.run(state, Command::Open(Location::read(&chat_path(plain()))));
    };
    show(&mut state, 2);
    assert_eq!(state.draft(), "go", "that may be the first");
    assert!(state.returned().is_some_and(Trouble::may_be_done));
    show(&mut state, 3);
    assert_eq!(state.draft(), "", "the second is there too");
}

/// What waited there before, for nobody known, may be the agent's, and is no sign of a later one when it takes that.
#[test]
fn words_that_waited_for_nobody_known_are_no_sign_of_the_same_ones_sent_after_them() {
    let world = World::new();
    let before = queued(&numbered(70), "go");
    world.keeps(waiting(), |held| held.queued.push(before));
    let mut state = world.open(&chat_path(waiting()));
    run(&mut state, [write("go"), say(here(waiting()), "go")]);
    let post = posts(&state).remove(0);
    let took = turn(2, &[asked("go")]);
    world.keeps(waiting(), |held| {
        held.queued.pop();
        held.turns.push(took);
    });
    hear(&mut state, &post, [failed()]);
    world.settle(&mut state);
    assert_eq!(state.draft(), "go", "the main agent took the other one");
    assert!(state.returned().is_some_and(Trouble::may_be_done));
}

#[test]
fn a_message_that_was_refused_is_not_counted_when_its_words_are_sent_again() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let refused = Heard::Refused(Trouble::Failed(refusal(422, "too long")));
    for (sent, heard) in [(1, refused), (2, failed())] {
        run(&mut state, [write("go"), say(here(quiet()), "go")]);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [heard]);
        world.settle(&mut state);
        assert_eq!(state.draft(), "go", "{sent}");
    }
    let turn = turn(3, &[asked("go")]);
    world.keeps(quiet(), |held| held.turns.push(turn));
    world.run(&mut state, Command::Reload);
    assert_eq!(state.draft(), "", "the one that arrived is the second");
}

/// A proxy that got no answer in time says so with a status of its own, and has passed the message on.
#[test]
fn a_message_that_a_proxy_gave_up_on_is_in_doubt_and_counts() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let send = |state: &mut State| {
        run(state, [write("go"), say(here(quiet()), "go")]);
        let post = posts(state).remove(0);
        hear(state, &post, [Heard::Refused(Trouble::Failed(gave_up()))]);
        world.settle(state);
        assert_eq!(state.draft(), "go");
        assert!(state.returned().is_some_and(Trouble::may_be_done));
    };
    let shows = |state: &mut State, seq| {
        let turn = turn(seq, &[asked("go")]);
        world.keeps(quiet(), |held| held.turns.push(turn));
        world.run(state, Command::Reload);
    };
    send(&mut state);
    send(&mut state);
    shows(&mut state, 3);
    assert_eq!(state.draft(), "go", "that may be the first");
    shows(&mut state, 4);
    assert_eq!((state.draft(), state.returned()), ("", None));
}

/// An answer has started once the service has the message, and says a little later that it took it.
#[test]
fn a_message_that_an_answer_is_still_to_take_is_no_sign_of_the_same_words_after_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let send = |state: &mut State| {
        run(state, [write("go"), say(here(quiet()), "go")]);
        posts(state).pop().unwrap()
    };
    let first = send(&mut state);
    hear(&mut state, &first, [Heard::Started]);
    let second = send(&mut state);
    hear(&mut state, &second, [Heard::Queued(waits(62, "go"))]);
    let third = send(&mut state);
    hear(&mut state, &third, [failed()]);
    hear(&mut state, &first, [took(61, "go"), took(62, "go")]);
    assert_eq!(state.draft(), "go", "two were taken, and three were sent");
    hear(&mut state, &first, [took(63, "go")]);
    assert_eq!(state.draft(), "");
}

/// Where a session has no sub-agent, whatever waits is for the main one.
#[test]
fn a_message_that_waits_in_a_session_with_no_sub_agent_has_arrived() {
    for (session, arrived) in [(plain(), true), (waiting(), false)] {
        let world = World::new();
        let mut state = world.open(&chat_path(session));
        run(&mut state, [write("go"), say(here(session), "go")]);
        let post = posts(&state).remove(0);
        let kept = queued(&numbered(70), "go");
        world.keeps(session, |held| held.queued.push(kept));
        hear(&mut state, &post, [failed()]);
        world.settle(&mut state);
        assert_eq!(state.draft(), if arrived { "" } else { "go" });
        assert_eq!(state.returned().is_none(), arrived);
    }
}

#[test]
fn a_message_with_no_answer_is_told_from_the_same_words_said_before() {
    let words = "Who was there?";
    for arrives in [false, true] {
        let world = World::new();
        let mut state = world.open(&chat_path(quiet()));
        run(&mut state, [write(words), say(here(quiet()), words)]);
        let post = posts(&state).remove(0);
        hear(&mut state, &post, [failed()]);
        if arrives {
            let turn = turn(3, &[asked(words)]);
            world.keeps(quiet(), |held| held.turns.push(turn));
        }
        world.settle(&mut state);
        assert_eq!(state.draft(), if arrives { "" } else { words });
        let trouble = state.returned();
        assert_eq!(trouble.is_none(), arrives);
    }
}

#[test]
fn a_message_with_no_answer_is_known_once_the_answer_under_way_takes_it() {
    let world = World::new();
    let mut state = answering(&world);
    run(&mut state, [write("next"), say(here(quiet()), "next")]);
    let [first, second] = posts(&state).try_into().unwrap();
    hear(&mut state, &second, [failed()]);
    hear(&mut state, &first, [committed(), took(62, "other")]);
    assert_eq!(state.draft(), "next");
    assert!(state.returned().is_some());
    hear(&mut state, &first, [took(63, "next"), text(None, "yes")]);
    assert!(said(&state, quiet(), None).ends_with("next|yes"));
    assert_eq!(state.draft(), "");
    assert!(state.returned().is_none());
}

#[test]
fn a_message_with_no_answer_is_told_from_one_like_it_that_is_still_to_be_taken() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [say(here(quiet()), "go")]);
    let first = posts(&state).remove(0);
    hear(&mut state, &first, [Heard::Started]);
    run(&mut state, [write("go"), say(here(quiet()), "go")]);
    let second = posts(&state).remove(1);
    hear(&mut state, &second, [failed()]);
    hear(&mut state, &first, [took(61, "go")]);
    assert_eq!(state.draft(), "go", "only the first was taken");
    hear(&mut state, &first, [took(62, "go")]);
    assert_eq!(state.draft(), "");
    run(&mut state, [write("go"), say(here(quiet()), "go")]);
    let third = posts(&state).remove(1);
    hear(&mut state, &third, [failed()]);
    hear(&mut state, &first, [took(63, "go")]);
    assert_eq!(state.draft(), "", "those taken before count once");
}

#[test]
fn a_read_that_a_message_cancels_is_asked_for_again_once_the_message_waits() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    world.keeps(waiting(), |held| held.pending.clear());
    let events = the_events(&state);
    state.hear(&events, happened(Happening::Decided(waiting())));
    assert!(!state.waits_for().is_empty(), "the event asks for a read");
    run(&mut state, [say(here(waiting()), "hm")]);
    let post = posts(&state).remove(0);
    let waits = waits(70, "hm");
    let queued = queued(&waits.id.to_string(), "hm");
    world.keeps(waiting(), |held| held.queued.push(queued));
    hear(&mut state, &post, [Heard::Queued(waits)]);
    world.settle(&mut state);
    let chat = state.shown_chat().unwrap();
    assert_eq!(chat.thread().shown().unwrap().asks().count(), 0);
    assert_eq!(queue(&state), ["And then?", "hm"]);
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
    let kept = turn(3, &[asked("go"), answered("one two")]);
    world.keeps(quiet(), |held| held.turns.push(kept));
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
        assert_eq!(state.told(), [expected]);
        let notice = state.notices().get(&NoticeKey::Broke(quiet())).unwrap();
        assert_eq!(notice.text, expected);
        assert_eq!(notice.to.to_string(), chat_path(quiet()));
        let to = notice.to.clone();
        world.run(&mut state, Command::Open(to));
        assert!(state.notices().is_empty());
        assert_eq!(state.told(), [""; 0]);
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
        let address = Address::New(context(PSYOPS));
        run(
            &mut state,
            [write("hi"), say(address, "hi"), write("and more")],
        );
        let post = posts(&state).remove(0);
        let visits = state.visits();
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
            // The session's view is another, as the web mounts it anew: what had the focus in the view is gone.
            assert_eq!(state.visits(), visits + 1);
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
    assert!(state.returned().is_some());
}

/// The answer that a session was made leads there while the person types the next search, and takes none of it. A place
/// that they go to themselves starts with nothing typed, and the one they come back to has its own.
#[test]
fn a_session_that_is_made_takes_nothing_that_is_typed_in_the_search() {
    let world = World::new();
    let list = format!("{}/chat", at(PSYOPS));
    let mut state = world.open(&list);
    let address = Address::New(context(PSYOPS));
    let typed = Command::Write(Field::Search, "half a".to_owned());
    run(&mut state, [write("hi"), say(address, "hi"), typed]);
    let post = posts(&state).remove(0);
    let made = world.chats.borrow_mut().make();
    let id = made.id;
    hear(&mut state, &post, [Heard::Made(made)]);
    assert!(matches!(state.view(), View::Session(view) if view.session == id));
    assert_eq!(state.query(), "half a");
    run(&mut state, [Command::Open(Location::HOME)]);
    assert_eq!(state.query(), "");
    run(&mut state, [Command::Back]);
    assert_eq!(state.query(), "half a");
}

#[test]
fn decisions_go_out_together_once_every_call_is_chosen() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let decide = Focus::View(InView::Decide);
    let offer = |state: &State| state.place(&decide).kind.click().cloned().unwrap();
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
    let Some(Ok(to)) = undecided.kind.click().cloned() else {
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
fn an_approval_is_for_one_call_until_the_person_says_always() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let approve = |always| Decision::Approve { always };
    let deny = || Decision::Deny {
        note: String::new(),
    };
    run(
        &mut state,
        [Command::Choose(waiting(), side, Choice::Approve)],
    );
    for (choice, expected) in [
        (Choice::Approve, approve(false)),
        (Choice::Always(true), approve(true)),
        (Choice::Always(false), approve(false)),
        (Choice::Always(true), approve(true)),
        (Choice::Deny, deny()),
    ] {
        run(&mut state, [Command::Choose(waiting(), main, choice)]);
        let decided = state.shown_chat().unwrap().decisions().unwrap();
        let decided: Vec<_> = decided.into_iter().map(|it| it.decision).collect();
        assert_eq!(decided, [expected, approve(false)], "{choice:?}");
    }
}

#[test]
fn always_allowing_sub_agents_names_the_context_they_work_over() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let [main, side] = calls();
    let choose = |call| Command::Choose(waiting(), call, Choice::Approve);
    run(&mut state, [choose(main), choose(side)]);
    let label = |state: &State, call| {
        let always = state.control(&Focus::View(InView::Always(call)));
        always.unwrap().label
    };
    assert_eq!(label(&state, main), "Always allow sub-agents on share");
    let side_path = format!("{}?agent={}", chat_path(waiting()), paused());
    world.run(&mut state, Command::Open(Location::read(&side_path)));
    assert_eq!(label(&state, side), "Always allow list");
}

#[test]
fn decisions_on_other_calls_than_those_that_wait_are_refused() {
    let world = World::new();
    let mut state = world.open(&chat_path(waiting()));
    let choose = |call| Command::Choose(waiting(), call, Choice::Approve);
    run(&mut state, calls().map(choose));
    let all = state.shown_chat().unwrap().decisions().unwrap();
    let check = |state: &State, decided: &[&Decided]| {
        let decided = decided.iter().copied().cloned().collect();
        state.check(&Command::Decide(waiting(), decided))
    };
    let [main, side] = &all[..] else {
        panic!("{all:?}");
    };
    let other = Decided {
        call: parse("\"call-9\""),
        decision: main.decision.clone(),
    };
    for wrong in [
        &[][..],
        &[main],
        &[side],
        &[main, main],
        &[main, &other],
        &[main, side, &other],
        &[main, side, side],
    ] {
        let checked = check(&state, wrong);
        assert_eq!(checked, Err(Refusal::NotThere), "{wrong:?}");
    }
    let idle = world.open(&chat_path(plain()));
    let nothing = Command::Decide(plain(), Vec::new());
    assert_eq!(idle.check(&nothing), Err(Refusal::NotThere));
    assert_eq!(check(&state, &[side, main]), Ok(()), "in any order");
    run(&mut state, [Command::Decide(waiting(), all.clone())]);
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
    let choose = |call, choice| Command::Choose(waiting(), call, choice);
    run(
        &mut state,
        [choose(main, Choice::Approve), choose(side, Choice::Approve)],
    );
    let decided = state.shown_chat().unwrap().decisions().unwrap();
    run(&mut state, [Command::Decide(waiting(), decided)]);
    let post = posts(&state).remove(0);
    let refused = Trouble::Failed(refusal(
        409,
        "the session holds no call awaiting a decision",
    ));
    hear(&mut state, &post, [Heard::Refused(refused)]);
    let chat = state.shown_chat().unwrap();
    assert_eq!(
        chat.chosen(main).approves,
        Some(true),
        "kept until it is known"
    );
    assert_eq!(
        chat.trouble().unwrap().to_string(),
        "the session holds no call awaiting a decision"
    );
    world.keeps(waiting(), |held| drop(held.pending.remove(0)));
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
    let start = Start {
        location: Location::read(&chat_path(waiting())),
        ..Start::in_zone(Zone::UTC)
    };
    let (mut state, told) = world.open_telling(start);
    let said = "2 calls wait for decisions: start_subagent (main agent), list (Survey), in \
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
    world.keeps(waiting(), |held| drop(held.pending.remove(0)));
    world.run(&mut state, Command::Reload);
    let notice = state.notices().get(&key).unwrap();
    assert_eq!(
        notice.text,
        "list (Survey) waits for a decision, in \u{201c}Hello?\u{201d}"
    );
    let side = format!("{}?agent={}", chat_path(waiting()), paused());
    assert_eq!(notice.to.to_string(), side);
    world.keeps(waiting(), |held| held.pending.clear());
    world.run(&mut state, Command::Reload);
    assert!(state.notices().is_empty());
}

#[test]
fn the_keys_of_the_composer_send_queue_interrupt_and_stop() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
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
    let place = state.place(&Focus::View(InView::Message));
    assert_eq!(route(&held, &place, &state.shortcuts()), None);

    let mut state = answering(&world);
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
    let begin = Command::Begin(Task::SaveAnswer(2));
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
    assert_eq!((name.as_deref(), *seq), (Some("ghosts.md"), 2));
    world.run(&mut state, save);
    let taken = state.take();
    assert_eq!(taken.told, ["Saved item 2."]);
    // The UI gives the focus back to the opener as the dialog closes; the state asks for none.
    assert_eq!(taken.focus, None);
    assert!(state.dialog().is_none());
    assert!(state.shown_chat().unwrap().saved_as(2).is_some());

    let keep = Focus::View(InView::Keep);
    let toggle = state.place(&keep).kind.click().cloned().unwrap().unwrap();
    world.run(&mut state, toggle);
    assert_eq!(state.told(), ["Saved the session."]);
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

/// A read of the session is under way when a message goes out. Its answer holds what the stream told already, so it
/// must not come in beside that.
#[test]
fn a_read_under_way_when_a_message_goes_out_tells_nothing_twice() {
    let world = World::new();
    let mut state = world.open(&chat_path(plain()));
    run(&mut state, [Command::Reload]);
    let is_read = |wait: &&Wait| matches!(wait.request, Request::Session(..));
    let read = state.waits_for().iter().find(is_read).unwrap().clone();
    run(&mut state, [say(here(plain()), "next")]);
    assert!(!state.waits_for().contains(&read), "it is cancelled");
    let post = posts(&state).remove(0);
    hear(
        &mut state,
        &post,
        [
            Heard::Started,
            took(61, "next"),
            text(None, "well"),
            committed(),
        ],
    );
    let kept = turn(2, &[asked("next"), answered("well")]);
    world.keeps(plain(), |held| held.turns.push(kept));
    let late = world.answer(&read.request).unwrap();
    state.answer(&read, late);
    hear(&mut state, &post, [text(None, "more")]);
    assert_eq!(said(&state, plain(), None), "One more|Yes.|next|well|more");
    hear(&mut state, &post, [ended(Ending::Done)]);
    assert!(
        state.waits_for().iter().any(|wait| is_read(&wait)),
        "its end asks for it"
    );
}
