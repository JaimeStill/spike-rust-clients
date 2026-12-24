//! The asks for files to be picked: one dialog at a time, and one answer to each.

use native_toolkit::{Ask, AskId, Event, Files, NoFiles, Picking};

/// What the backend is to open, with the title.
fn opened(picking: &mut Picking) -> (String, AskId) {
    match picking.due() {
        Some(Ask::Open(title, id)) => (title, id),
        other => panic!("nothing to open: {other:?}"),
    }
}

/// A dialog that was given up may answer late, where the system can't close it: its files aren't the next one's.
#[test]
fn an_answer_is_for_its_own_ask_alone() {
    let mut picking = Picking::default();
    picking.ask(Some("one"));
    let (title, first) = opened(&mut picking);
    assert_eq!((title.as_str(), picking.due()), ("one", None), "told once");
    picking.ask(None);
    assert_eq!(picking.due(), Some(Ask::Close));
    assert_eq!(picking.answers().count(), 1, "it is taken back");
    picking.ask(Some("two"));
    let (_, second) = opened(&mut picking);
    picking.answer(first, Err(NoFiles::Empty));
    assert_eq!(picking.answers().count(), 0, "the first answers late");
    assert!(picking.is_open());
    for times in [1, 0] {
        picking.answer(second, Err(NoFiles::Empty));
        assert_eq!(picking.answers().count(), times);
    }
}

/// A program waits until it has heard the answer, and not only until there is one.
#[test]
fn an_ask_is_open_until_its_answer_is_heard() {
    let mut picking = Picking::default();
    assert!(!picking.is_open());
    picking.ask(Some("one"));
    assert!(picking.is_open());
    let (_, id) = opened(&mut picking);
    picking.answer(id, Err(NoFiles::Empty));
    assert!(picking.is_open(), "nobody has heard it");
    assert_eq!(picking.answers().count(), 1);
    assert!(!picking.is_open());
}

/// A backend may hear of several asks at once. What it opened is closed or replaced, however they came, and what it never
/// opened isn't closed.
#[test]
fn a_dialog_that_was_opened_is_always_closed() {
    let mut picking = Picking::default();
    picking.ask(Some("one"));
    picking.ask(None);
    assert_eq!(picking.due(), None, "it was never opened");
    picking.ask(Some("two"));
    opened(&mut picking);
    picking.ask(None);
    picking.ask(Some("three"));
    picking.ask(None);
    assert_eq!(picking.due(), Some(Ask::Close), "the second is open still");
    assert_eq!(picking.due(), None);
}

/// The files that were picked may come in the very frame in which the program takes its ask back, and asks anew. They are
/// not what the new ask is answered with.
#[test]
fn an_answer_that_nobody_has_heard_goes_with_its_ask() {
    let mut picking = Picking::default();
    picking.ask(Some("one"));
    let (_, first) = opened(&mut picking);
    picking.answer(first, Err(NoFiles::Empty));
    picking.ask(None);
    picking.ask(Some("two"));
    let heard: Vec<Event> = picking.answers().collect();
    let is_taken_back =
        |it: &Event| matches!(it, Event::Files(Files::Picked(Err(NoFiles::TakenBack))));
    assert!(heard.len() == 1 && is_taken_back(&heard[0]), "{heard:?}");
    let (title, _) = opened(&mut picking);
    assert_eq!((title.as_str(), picking.is_open()), ("two", true));
}
