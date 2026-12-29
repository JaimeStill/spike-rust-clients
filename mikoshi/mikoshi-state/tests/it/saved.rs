//! What is kept of a chat: a session that is saved, and its answers saved as analyses.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::chat::{
    chat_path, committed, ended, happened, hear, here, plain, posts, quiet, say, text, the_events,
    took,
};
use crate::support::states::run;
use crate::support::{
    ANALYSIS, Frame, PSYOPS, SHARE, TAPES, TOUR, VIEWS, World, ZULU, context, gone, item, refusal,
    silence,
};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{self, Happening};
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::chat::{answered, asked, turn};
use mikoshi_state::chat::Chat;
use mikoshi_state::command::{Change, Command, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::kit::controls::{Key, Press, route};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Request, Wait};
use mikoshi_state::state::State;

const NAME: fn(u32) -> Focus = |seq| Focus::Dialog(InDialog::AnswerName(seq));
const SAVE: fn(u32) -> Focus = |seq| Focus::Dialog(InDialog::Answer(seq));
const SAVED: fn(u32) -> Focus = |seq| Focus::Dialog(InDialog::SavedAs(seq));

/// The dialog of the answers of a session with these, each after its question.
fn listing(world: &World, answers: &[&str]) -> State {
    let turns = (1..)
        .zip(answers)
        .map(|(seq, said)| turn(seq, &[asked("a"), answered(said)]));
    world.keeps(plain(), |held| held.turns = turns.collect());
    let mut state = world.open(&chat_path(plain()));
    run(&mut state, [Command::Begin(Task::Answers)]);
    state
}

fn write(seq: u32, name: &str) -> Command {
    Command::Write(Field::AnswerName(seq), name.to_owned())
}

fn label(state: &State, focus: &Focus) -> Option<String> {
    Some(state.control(focus)?.label)
}

/// What a press of the control does, or why it does nothing.
fn press(state: &State, focus: &Focus) -> Result<Command, Refusal> {
    let offer = state.place(focus).kind.click().cloned();
    offer.unwrap_or(Err(Refusal::NotThere))
}

/// The change that is under way.
fn sent(state: &State) -> Wait {
    let mut waits = state.waits_for().into_iter();
    waits
        .find(|it| matches!(it.request, Request::Change(..)))
        .unwrap()
}

/// Has the change's answer lost, after `arrives` says whether the service did it. Nothing is read meanwhile.
fn lose_answer(world: &World, state: &mut State, arrives: bool) {
    let sent = sent(state);
    if arrives {
        assert!(world.answer(&sent.request).is_some());
    }
    state.answer(&sent, sent.request.failed(silence()));
}

fn notices(state: &State) -> Vec<String> {
    state
        .notices()
        .iter()
        .map(|(_, it)| it.text.clone())
        .collect()
}

/// What a person is told as an answer is saved.
fn told_as(seq: u32, name: &str) -> String {
    format!("Answer {seq} is saved as {name}. The link to it is under Answers.")
}

/// The names of the analyses there are.
fn analyses(world: &World) -> Vec<String> {
    let chats = world.chats.borrow();
    chats
        .analyses
        .iter()
        .map(|(.., name)| name.clone())
        .collect()
}

#[test]
fn answers_are_saved_one_after_another_in_one_dialog_each_under_its_name() {
    let world = World::new();
    let mut state = listing(&world, &["Yes.", "No."]);
    assert_eq!(state.first_control(), Some(NAME(1)));
    assert_eq!(
        label(&state, &NAME(1)).unwrap(),
        "Analysis name for answer 1"
    );
    assert_eq!(
        label(&state, &SAVE(2)).unwrap(),
        "Save as analysis: answer 2, No."
    );
    assert_eq!(state.control(&SAVED(1)), None);
    run(&mut state, [write(1, " ghosts.md "), write(2, "other")]);
    let enter = route(&Press::from(Key::Enter), &state.place(&NAME(1)), &[]);
    let save = press(&state, &SAVE(1)).unwrap();
    assert_eq!(
        enter,
        Some(Ok(save.clone())),
        "Enter in the field does the same"
    );
    let expected = Change::SaveAnswer {
        context: context(PSYOPS),
        session: plain(),
        seq: 1,
        name: Some("ghosts.md".to_owned()),
    };
    assert_eq!(save, Command::Change(expected));
    world.run(&mut state, save);
    let taken = state.take();
    assert_eq!(taken.told, [told_as(1, "ghosts.md")]);
    assert_eq!(state.control(&NAME(1)), None);
    assert_eq!(
        taken.focus, None,
        "the UI goes on from the field that is gone"
    );
    assert_eq!(label(&state, &SAVED(1)).unwrap(), "ghosts.md");
    assert_eq!(state.answer_name(2), "other");

    run(&mut state, [write(2, "  ")]);
    let save = press(&state, &SAVE(2)).unwrap();
    world.run(&mut state, save);
    assert_eq!(state.told(), [told_as(2, "answer-2.md")]);
    assert_eq!(analyses(&world), ["ghosts.md", "answer-2.md"]);
    let follow = press(&state, &SAVED(1)).unwrap();
    let there = Location::Item {
        context: context(PSYOPS),
        item: item(ANALYSIS),
    };
    assert_eq!(follow, Command::Open(there.clone()));
    // Every one is saved, so the dialog opens at its heading.
    run(&mut state, [Command::Close, Command::Begin(Task::Answers)]);
    assert_eq!(state.first_control(), Some(Focus::Dialog(InDialog::Top)));
    world.run(&mut state, follow);
    assert_eq!(state.location(), there);
}

/// The session's controls are the same however many answers are saved. The open dialog says what each was saved as, and a
/// notice does for one that was saved once that was closed, until what it leads to is gone.
#[test]
fn a_saved_answer_adds_nothing_to_the_session_and_is_told_once() {
    let world = World::new();
    let mut state = listing(&world, &["Yes.", "No."]);
    let session = |state: &mut State| {
        run(state, [Command::Close]);
        let controls = state.controls();
        run(state, [Command::Begin(Task::Answers)]);
        controls
    };
    let before = session(&mut state);
    let save = press(&state, &SAVE(1)).unwrap();
    world.run(&mut state, save);
    assert_eq!(session(&mut state), before);
    assert_eq!(notices(&state), [""; 0], "the dialog said so");

    let save = press(&state, &SAVE(2)).unwrap();
    run(&mut state, [save, Command::Close]);
    world.settle(&mut state);
    assert_eq!(state.controls(), before);
    assert_eq!(notices(&state), [told_as(2, "answer-2.md")]);
    let all: Vec<_> = state
        .notices()
        .iter()
        .map(|(_, it)| it.to.clone())
        .collect();
    let [Location::Item { item, .. }] = all[..] else {
        panic!("{all:?}");
    };
    let events = the_events(&state);
    state.hear(&events, happened(Happening::ItemDeleted(item)));
    assert_eq!(notices(&state), [""; 0]);
}

/// The service makes another analysis of the same answer each time it is asked to.
#[test]
fn an_answer_is_saved_once_however_often_it_is_asked_for() {
    let world = World::new();
    let mut state = listing(&world, &["Yes.", "No."]);
    let save = press(&state, &SAVE(1)).unwrap();
    run(&mut state, [save.clone()]);
    assert_eq!(press(&state, &SAVE(1)), Err(Refusal::Busy));
    assert_eq!(state.check(&write(1, "x")), Err(Refusal::Busy));
    world.settle(&mut state);
    // The button is where it was, for a press that comes late.
    assert_eq!(press(&state, &SAVE(1)), Err(Refusal::IsSaved));
    assert_eq!(label(&state, &SAVE(1)).unwrap(), "Saved: answer 1");
    assert_eq!(state.check(&save), Err(Refusal::IsSaved));
    let Command::Change(Change::SaveAnswer {
        context,
        session,
        seq,
        ..
    }) = save
    else {
        panic!("{save:?}");
    };
    let name = Some("another name".to_owned());
    let other = Change::SaveAnswer {
        context,
        session,
        seq,
        name,
    };
    run(&mut state, [Command::Close]);
    assert_eq!(state.check(&Command::Change(other)), Err(Refusal::IsSaved));
    assert_eq!(analyses(&world), ["answer-1.md"]);
}

/// What was saved is gone, so the person can save it again.
#[test]
fn an_answer_whose_analysis_was_deleted_can_be_saved_again() {
    let world = World::new();
    let mut state = listing(&world, &["Yes."]);
    let save = press(&state, &SAVE(1)).unwrap();
    world.run(&mut state, save.clone());
    let events = the_events(&state);
    state.hear(&events, happened(Happening::ItemDeleted(item(ANALYSIS))));
    assert_eq!(press(&state, &SAVE(1)), Ok(save));
    assert_eq!(state.control(&SAVED(1)), None);
}

/// The way of a person who saves an answer, reads on elsewhere, and comes back once the chat itself is let go of.
#[test]
fn what_was_saved_and_what_was_written_outlast_the_chat() {
    let world = World::new();
    let mut state = listing(&world, &["Yes.", "No."]);
    let save = press(&state, &SAVE(1)).unwrap();
    world.run(&mut state, save.clone());
    run(&mut state, [write(2, "ghosts.md"), Command::Close]);
    let places = [SHARE, PSYOPS, TAPES, TOUR, VIEWS, ZULU].map(|it| Location::Context(context(it)));
    for place in places {
        world.run(&mut state, Command::Open(place));
    }
    assert!(state.chat(plain()).is_none(), "the chat is let go of");
    assert_eq!(state.check(&save), Err(Refusal::IsSaved));
    let there = |session| Location::Session {
        context: context(PSYOPS),
        session,
        agent: None,
    };
    world.run(&mut state, Command::Open(there(quiet())));
    world.run(&mut state, Command::Open(there(plain())));
    run(&mut state, [Command::Begin(Task::Answers)]);
    assert_eq!(press(&state, &SAVE(1)), Err(Refusal::IsSaved));
    assert_eq!(label(&state, &SAVED(1)).unwrap(), "answer-1.md");
    let save = press(&state, &SAVE(2)).unwrap();
    world.run(&mut state, save);
    assert_eq!(analyses(&world), ["answer-1.md", "ghosts.md"]);
}

/// The service saves no refusal, and says so of a turn that holds nothing else.
#[test]
fn a_turn_that_only_refuses_is_not_offered() {
    let world = World::new();
    let refused = r#"{"type":"message","role":"assistant","content":[{"type":"refusal","refusal":"I can't."}]}"#;
    world.keeps(plain(), |held| {
        held.turns = vec![
            turn(1, &[asked("a"), answered("Yes.")]),
            turn(2, &[asked("b"), refused.to_owned()]),
        ];
    });
    let mut state = world.open(&chat_path(plain()));
    run(&mut state, [Command::Begin(Task::Answers)]);
    assert!(press(&state, &SAVE(1)).is_ok());
    assert_eq!(state.control(&SAVE(2)), None);
}

/// Another look would say the same, so the person decides.
#[test]
fn an_answer_that_cannot_be_looked_for_is_in_doubt_no_more() {
    let too_many = "Too many items hold the same text to look through";
    let sure = "Saving answer 1: No answer came, and what became of it can't be found out";
    for (error, why) in [
        (gone(), ": the session is gone."),
        (
            Error::Invalid(too_many.to_owned()),
            ". Too many items hold the same text to look through. Trying again may do it twice.",
        ),
    ] {
        let told = format!("{sure}{why}");
        let world = World::new();
        let mut state = listing(&world, &["Yes."]);
        let save = press(&state, &SAVE(1)).unwrap();
        run(&mut state, [save.clone()]);
        lose_answer(&world, &mut state, false);
        state.take();
        state.settle_with(|request| Some(request.failed(error.clone())));
        assert_eq!(state.told(), std::slice::from_ref(&told));
        assert_eq!(state.trouble().as_ref(), Some(&told));
        assert_eq!(notices(&state), [told]);
        assert_eq!(press(&state, &SAVE(1)), Ok(save));
        let events = the_events(&state);
        state.hear(&events, happened(Happening::ItemMade(item(ANALYSIS))));
        assert_eq!(state.waits_for(), [], "it isn't looked for again");
    }
}

/// Until somebody looked, nobody knows whether it was saved, and the service would save it twice.
#[test]
fn an_answer_whose_save_got_no_answer_is_looked_for_before_it_is_saved_again() {
    for arrives in [true, false] {
        let world = World::new();
        let mut state = listing(&world, &["Yes.", "No."]);
        run(&mut state, [write(2, "ghosts.md")]);
        let save = press(&state, &SAVE(2)).unwrap();
        run(&mut state, [save.clone()]);
        lose_answer(&world, &mut state, arrives);
        let said = state.trouble().unwrap();
        assert!(said.starts_with("Saving answer 2: No answer came, so it may have been done"));
        assert_eq!(notices(&state), [said], "for when the dialog is closed");
        let held_back = |state: &State| match press(state, &SAVE(2)) {
            Err(Refusal::Unfinished(why)) => assert!(why.starts_with("Nobody knows yet")),
            other => panic!("{other:?}"),
        };
        held_back(&state);
        assert!(press(&state, &SAVE(1)).is_ok(), "the others can be saved");
        state.settle_with(|request| Some(request.failed(silence())));
        held_back(&state);
        let said = state.trouble().unwrap();
        assert!(said.contains("Finding out failed. "), "{said}");
        assert!(said.ends_with("once the connection comes back, or when you reload."));
        assert_eq!(notices(&state), [said]);
        assert_eq!(state.waits_for(), [], "it is asked once");
        state.take();
        // The service is back.
        let events = the_events(&state);
        let back = events::Heard::Connected { missed: true };
        state.hear(&events, Heard::Events(back));
        world.settle(&mut state);
        if arrives {
            assert_eq!(state.told(), [told_as(2, "ghosts.md")]);
            assert_eq!((state.trouble(), notices(&state)), (None, vec![]));
            assert_eq!(label(&state, &SAVED(2)).unwrap(), "ghosts.md");
            assert_eq!(press(&state, &SAVE(2)), Err(Refusal::IsSaved));
        } else {
            let said = state.trouble().unwrap();
            assert!(said.contains("so it wasn't saved yet"), "{said}");
            assert_eq!(state.told(), std::slice::from_ref(&said));
            assert_eq!(notices(&state), [said]);
            assert_eq!(press(&state, &SAVE(2)), Ok(save.clone()), "the name stays");
            world.run(&mut state, save);
            assert_eq!((state.trouble(), notices(&state)), (None, vec![]));
        }
        assert_eq!(analyses(&world), ["ghosts.md"]);
    }
}

/// It was looked for before the save came in: once the service tells of an item, it is looked for again.
#[test]
fn a_save_that_comes_in_late_is_learnt_when_the_service_tells_of_an_item() {
    let world = World::new();
    let mut state = listing(&world, &["Yes."]);
    let save = press(&state, &SAVE(1)).unwrap();
    run(&mut state, [save, Command::Close]);
    let late = sent(&state);
    lose_answer(&world, &mut state, false);
    world.settle(&mut state);
    assert!(notices(&state)[0].contains("so it wasn't saved yet"));
    state.take();
    assert!(world.answer(&late.request).is_some());
    let events = the_events(&state);
    let made = || happened(Happening::ItemMade(item(ANALYSIS)));
    state.hear(&events, made());
    world.settle(&mut state);
    assert_eq!(state.told(), [told_as(1, "answer-1.md")]);
    assert_eq!(notices(&state), [told_as(1, "answer-1.md")]);
    state.hear(&events, made());
    assert_eq!(state.waits_for(), [], "nothing is in doubt any more");
}

/// Of several, whoever made them, it is called by the one that this save was to make.
#[test]
fn an_answer_that_was_saved_before_is_said_to_be_saved_as_what_is_there() {
    let world = World::new();
    for name in ["mine", "theirs"] {
        world.chats.borrow_mut().save_answer(plain(), 1, Some(name));
    }
    let lost_as = |name: &str| {
        let mut state = listing(&world, &["Yes."]);
        run(&mut state, [write(1, name)]);
        let save = press(&state, &SAVE(1)).unwrap();
        run(&mut state, [save]);
        lose_answer(&world, &mut state, false);
        world.settle(&mut state);
        label(&state, &SAVED(1)).unwrap()
    };
    assert_eq!(lost_as("mine"), "mine");
    assert_eq!(lost_as("another"), "theirs", "the newest");
}

#[test]
fn a_refused_save_says_which_answer_and_keeps_its_name() {
    let world = World::new();
    let mut state = listing(&world, &["Yes.", "No."]);
    run(&mut state, [write(2, "ghosts.md")]);
    let save = press(&state, &SAVE(2)).unwrap();
    run(&mut state, [save.clone()]);
    let own = sent(&state);
    state.answer(
        &own,
        own.request
            .failed(refusal(400, "the turn has no answer text")),
    );
    let said = state.trouble().unwrap();
    assert_eq!(said, "Saving answer 2: T: the turn has no answer text.");
    assert_eq!(
        state.told(),
        [said],
        "in the same words, so that it is told once"
    );
    assert_eq!(notices(&state), [""; 0], "the dialog says it");
    assert_eq!(press(&state, &SAVE(2)), Ok(save));
    // Closed and opened, it is as the person left it.
    run(&mut state, [Command::Close, Command::Begin(Task::Answers)]);
    assert_eq!(state.answer_name(2), "ghosts.md");
    assert_eq!(state.trouble(), None);
}

/// The number of an answer that has just streamed was counted here. The service may have kept others since.
#[test]
fn an_answer_is_saved_by_the_number_the_service_gave_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(plain()));
    run(&mut state, [say(here(plain()), "next")]);
    let post = posts(&state).remove(0);
    let stream = [
        Heard::Started,
        took(61, "next"),
        text(None, "well"),
        committed(),
    ];
    hear(&mut state, &post, stream);
    let labels = |state: &State| -> Vec<String> {
        let rows = (1..5).filter_map(|seq| label(state, &SAVE(seq)));
        rows.collect()
    };
    run(&mut state, [Command::Begin(Task::Answers)]);
    assert_eq!(labels(&state), ["Save as analysis: answer 1, Yes."]);
    let counted = Change::SaveAnswer {
        context: context(PSYOPS),
        session: plain(),
        seq: 2,
        name: None,
    };
    assert_eq!(
        state.check(&Command::Change(counted)),
        Err(Refusal::NotThere)
    );
    hear(&mut state, &post, [ended(Ending::Done)]);
    // Someone else's turn came between.
    world.keeps(plain(), |held| {
        held.turns.push(turn(2, &[asked("theirs"), answered("no")]));
        held.turns.push(turn(3, &[asked("next"), answered("well")]));
    });
    world.settle(&mut state);
    assert_eq!(
        labels(&state)[1..],
        [
            "Save as analysis: answer 2, no",
            "Save as analysis: answer 3, well"
        ]
    );
}

fn is_saved(state: &State, session: SessionId) -> bool {
    let thread = state.chat(session).unwrap().thread().shown().unwrap();
    thread.session().is_saved
}

/// Saves the session that shows, or saves it no longer.
fn keep(state: &State) -> Command {
    let chat = state.shown_chat().unwrap();
    let is_saved = is_saved(state, chat.id());
    Command::Change(Change::SaveSession(chat.context(), chat.id(), !is_saved))
}

#[test]
fn a_session_is_saved_and_unsaved_and_a_person_is_told_what_becomes_of_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let toggle = |state: &mut State| {
        let toggle = keep(state);
        world.run(state, toggle);
        state.told()
    };
    assert_eq!(toggle(&mut state), ["Saved the session."]);
    assert!(is_saved(&state, quiet()));
    assert_eq!(toggle(&mut state), ["The session is no longer saved."]);
    assert!(!is_saved(&state, quiet()));
    let kept = "the server keeps it until it is deleted, saved or not";
    assert_eq!(state.becomes_of_session(), kept);
}

/// An older service deletes a session that isn't saved by its age, and a person is told that before and after.
#[test]
fn an_older_service_deletes_a_session_that_is_no_longer_saved_and_a_person_is_told() {
    let world = World::new();
    world.store.sessions.lock().unwrap().is_older = true;
    let mut state = world.open(&chat_path(quiet()));
    let when = "30 days after its last message or its unsaving, unless the server is set otherwise";
    let before = format!("until it is saved, the server deletes it {when}");
    assert_eq!(state.becomes_of_session(), before);
    for expected in [
        "Saved the session.".to_owned(),
        format!("The session is no longer saved. The server deletes it {when}."),
    ] {
        let toggle = keep(&state);
        world.run(&mut state, toggle);
        assert_eq!(state.told(), [expected]);
    }
}

/// The session itself says whether it is saved, so it is read again, also while an answer streams into it.
#[test]
fn a_session_whose_save_got_no_answer_shows_as_the_service_has_it() {
    for (arrives, is_answering) in [(true, false), (false, false), (true, true), (false, true)] {
        let world = World::new();
        let mut state = world.open(&chat_path(plain()));
        if is_answering {
            run(&mut state, [say(here(plain()), "go")]);
            let post = posts(&state).remove(0);
            let stream = [Heard::Started, took(61, "go"), text(None, "one ")];
            hear(&mut state, &post, stream);
        }
        let edition = state.shown_chat().unwrap().edition();
        let save = keep(&state);
        run(&mut state, [save.clone()]);
        lose_answer(&world, &mut state, arrives);
        let said = notices(&state).remove(0);
        assert!(
            said.starts_with("Saving the session: No answer came"),
            "{said}"
        );
        state.take();
        state.settle_with(|request| Some(request.failed(silence())));
        let said = notices(&state).remove(0);
        assert!(said.contains("Finding out failed. "), "{said}");
        state.take();
        let events = the_events(&state);
        let back = events::Heard::Connected { missed: true };
        state.hear(&events, Heard::Events(back));
        world.settle(&mut state);
        assert_eq!(is_saved(&state, plain()), arrives);
        if arrives {
            assert_eq!(state.told(), ["Saved the session."]);
            assert_eq!(notices(&state), [""; 0]);
        } else {
            let said = "Saving the session: No answer came, but it isn't saved. You can try again.";
            assert_eq!(state.told(), [said]);
            assert_eq!(notices(&state), [said]);
            world.run(&mut state, save);
            assert_eq!(notices(&state), [""; 0]);
        }
        if is_answering {
            let now = state.shown_chat().unwrap().edition();
            assert_eq!(now, edition, "what streams isn't read over");
        }
    }
}

/// Such a read is for the doubt alone, so however that went the session shows what it showed.
#[test]
fn a_read_for_a_doubt_leaves_the_session_that_an_answer_streams_into_as_it_is() {
    let world = World::new();
    let mut opened = world.open(&chat_path(plain()));
    run(&mut opened, [say(here(plain()), "go")]);
    let post = posts(&opened).remove(0);
    let stream = [Heard::Started, took(61, "go"), text(None, "one ")];
    hear(&mut opened, &post, stream);
    let save = keep(&opened);
    run(&mut opened, [save]);
    lose_answer(&world, &mut opened, true);
    let is_read = |wait: &&Wait| matches!(wait.request, Request::Session(..));
    let read = opened.waits_for().iter().find(is_read).unwrap().clone();
    let before = opened.shown_chat().unwrap().clone();
    // Whether it is saved is what the read is for.
    let said = |chat: &Chat| chat.thread().shown().unwrap().lane(None).unwrap().clone();
    let whys = [silence(), refusal(403, "no")];
    let answers = whys.map(|why| read.request.failed(why));
    for answer in answers
        .into_iter()
        .chain([world.answer(&read.request).unwrap()])
    {
        let told = format!("{answer:?}");
        let mut state = opened.clone();
        state.answer(&read, answer);
        let chat = state.shown_chat().unwrap();
        assert_eq!(said(chat), said(&before), "{told}");
        assert_eq!(chat.thread().error(), None, "{told}");
        assert!(!chat.thread().is_reading(), "{told}");
        assert_eq!((chat.edition(), posts(&state).len()), (before.edition(), 1));
    }
}

#[test]
fn a_session_that_cannot_be_saved_says_why() {
    let world = World::new();
    let mut state = world.open(&chat_path(plain()));
    let save = keep(&state);
    run(&mut state, [save.clone()]);
    let own = sent(&state);
    state.answer(&own, own.request.failed(refusal(403, "no")));
    assert_eq!(notices(&state), ["Saving the session: T: no."]);
    assert!(!is_saved(&state, plain()));
    // It is gone by the time that it is looked for.
    run(&mut state, [save, Command::Open(Location::HOME)]);
    lose_answer(&world, &mut state, false);
    state.take();
    state.settle_with(|request| match request {
        Request::Session(..) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    assert_eq!(state.told(), ["The session is gone."]);
    assert_eq!(notices(&state), [""; 0]);
}
