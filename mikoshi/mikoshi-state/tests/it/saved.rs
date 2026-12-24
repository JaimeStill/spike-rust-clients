//! What is kept of a chat: a session that is saved, and its answers saved as analyses.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::chat::{
    chat_path, committed, ended, happened, hear, here, plain, posts, quiet, say, text, the_events,
    took,
};
use crate::support::states::run;
use crate::support::{ANALYSIS, Frame, PSYOPS, World, context, gone, item, refusal, silence};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_domain::events::{self, Happening};
use mikoshi_domain::id::SessionId;
use mikoshi_fixture::chat::{answered, asked, turn};
use mikoshi_state::command::{Change, Command, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::kit::controls::{Key, Kind, Press, route};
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
    assert_eq!(taken.told, ["Saved ghosts.md."]);
    assert_eq!(state.control(&NAME(1)), None);
    assert_eq!(
        taken.focus, None,
        "the UI goes on from the field that is gone"
    );
    assert_eq!(label(&state, &SAVED(1)).unwrap(), "ghosts.md");
    assert_eq!(state.shown_chat().unwrap().answer_name(2), "other");

    run(&mut state, [write(2, "  ")]);
    let save = press(&state, &SAVE(2)).unwrap();
    world.run(&mut state, save);
    assert_eq!(state.told(), ["Saved answer-2.md."]);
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
        assert_eq!(state.waits_for(), [], "it is asked once");
        state.take();
        // The service is back.
        let events = the_events(&state);
        let back = events::Heard::Connected { missed: true };
        state.hear(&events, Heard::Events(back));
        world.settle(&mut state);
        if arrives {
            assert_eq!(state.told(), ["Answer 2 is saved as ghosts.md."]);
            assert_eq!((state.trouble(), notices(&state)), (None, vec![]));
            assert_eq!(label(&state, &SAVED(2)).unwrap(), "ghosts.md");
            assert_eq!(press(&state, &SAVE(2)), Err(Refusal::IsSaved));
        } else {
            let said = state.trouble().unwrap();
            assert!(said.contains("so it wasn't saved"), "{said}");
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
    assert!(notices(&state)[0].contains("so it wasn't saved"));
    state.take();
    assert!(world.answer(&late.request).is_some());
    let events = the_events(&state);
    let made = || happened(Happening::ItemMade(item(ANALYSIS)));
    state.hear(&events, made());
    world.settle(&mut state);
    assert_eq!(state.told(), ["Answer 1 is saved as answer-1.md."]);
    assert_eq!(notices(&state), [""; 0]);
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
    assert_eq!(said, "Saving answer 2: the turn has no answer text");
    assert_eq!(
        state.told(),
        [said],
        "in the same words, so that it is told once"
    );
    assert_eq!(notices(&state), [""; 0], "the dialog says it");
    assert_eq!(press(&state, &SAVE(2)), Ok(save));
    // Closed and opened, it is as the person left it.
    run(&mut state, [Command::Close, Command::Begin(Task::Answers)]);
    assert_eq!(state.shown_chat().unwrap().answer_name(2), "ghosts.md");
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

const KEEP: Focus = Focus::View(InView::Keep);

#[test]
fn a_session_is_saved_and_unsaved_and_a_person_is_told_what_becomes_of_it() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let toggle = |state: &mut State| {
        let toggle = press(state, &KEEP).unwrap();
        world.run(state, toggle);
        state.told()
    };
    assert_eq!(toggle(&mut state), ["Saved the session."]);
    let keep = state.control(&KEEP).unwrap();
    assert!(matches!(keep.kind, Kind::Check { checked: true, .. }));
    let told = "The session is no longer saved. The server deletes it once nobody has used it for 30 days.";
    assert_eq!(toggle(&mut state), [told]);
    assert!(!is_saved(&state, quiet()));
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
        let save = press(&state, &KEEP).unwrap();
        run(&mut state, [save.clone()]);
        lose_answer(&world, &mut state, arrives);
        let said = notices(&state).remove(0);
        assert!(
            said.starts_with("Saving the session: No answer came"),
            "{said}"
        );
        state.take();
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

#[test]
fn a_session_that_cannot_be_saved_says_why() {
    let world = World::new();
    let mut state = world.open(&chat_path(plain()));
    let save = press(&state, &KEEP).unwrap();
    run(&mut state, [save.clone()]);
    let own = sent(&state);
    state.answer(&own, own.request.failed(refusal(403, "no")));
    assert_eq!(notices(&state), ["Saving the session: no"]);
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
