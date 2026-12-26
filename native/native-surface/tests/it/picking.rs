//! The asks for files to be picked: one dialog at a time, and one answer to each.

use native_surface::{Ask, AskId, Dialog, Event, FileList, Files, NoFiles, Picking};

/// What the backend is to open, with the title.
fn opened(picking: &mut Picking) -> (String, AskId) {
    match picking.due() {
        Some(Ask::Open(dialog, id)) => (dialog.title, id),
        other => panic!("nothing to open: {other:?}"),
    }
}

/// A dialog that was given up may answer late, where the system can't close it: its files aren't the next one's.
#[test]
fn an_answer_is_for_its_own_ask_alone() {
    let mut picking = Picking::default();
    picking.ask(Some(Dialog::files("one")));
    let (title, first) = opened(&mut picking);
    assert_eq!((title.as_str(), picking.due()), ("one", None), "told once");
    picking.ask(None);
    assert_eq!(picking.due(), Some(Ask::Close));
    assert_eq!(picking.answers().count(), 1, "it is taken back");
    picking.ask(Some(Dialog::files("two")));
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
    picking.ask(Some(Dialog::files("one")));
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
    picking.ask(Some(Dialog::files("one")));
    picking.ask(None);
    assert_eq!(picking.due(), None, "it was never opened");
    picking.ask(Some(Dialog::files("two")));
    opened(&mut picking);
    picking.ask(None);
    picking.ask(Some(Dialog::files("three")));
    picking.ask(None);
    assert_eq!(picking.due(), Some(Ask::Close), "the second is open still");
    assert_eq!(picking.due(), None);
}

/// The files that were picked may come in the very frame in which the program takes its ask back, and asks anew. They are
/// not what the new ask is answered with.
#[test]
fn an_answer_that_nobody_has_heard_goes_with_its_ask() {
    let mut picking = Picking::default();
    picking.ask(Some(Dialog::files("one")));
    let (_, first) = opened(&mut picking);
    picking.answer(first, Err(NoFiles::Empty));
    picking.ask(None);
    picking.ask(Some(Dialog::files("two")));
    let heard: Vec<Event> = picking.answers().collect();
    let is_taken_back =
        |it: &Event| matches!(it, Event::Files(Files::Picked(Err(NoFiles::TakenBack))));
    assert!(heard.len() == 1 && is_taken_back(&heard[0]), "{heard:?}");
    let (title, _) = opened(&mut picking);
    assert_eq!((title.as_str(), picking.is_open()), ("two", true));
}

/// Files that are picked are never taken for a place, nor a place for files to take.
#[test]
fn an_answer_is_of_the_kind_that_was_asked_for() {
    let list = |paths: &[&str]| FileList::new(paths.iter().map(|it| Ok(it.into())));
    let one = if cfg!(windows) { "C:\\a.pdf" } else { "/a.pdf" };
    let two = if cfg!(windows) { "C:\\b.pdf" } else { "/b.pdf" };
    for (came, is_place) in [
        (list(&[one]), true),
        (list(&[one, two]), false),
        (list(&["a.pdf"]), false),
    ] {
        for dialog in [Dialog::files("one"), Dialog::place("one", "a.pdf")] {
            let mut picking = Picking::default();
            picking.ask(Some(dialog.clone()));
            let is_for = dialog.place.is_some();
            let (_, id) = opened(&mut picking);
            assert_eq!(picking.is_for_place(), is_for);
            picking.answer(id, came.clone());
            assert_eq!(picking.is_for_place(), is_for, "nobody has heard it");
            let heard: Vec<Event> = picking.answers().collect();
            let is_right = match &heard[..] {
                [Event::Files(Files::Picked(files))] => dialog.place.is_none() && *files == came,
                [Event::Files(Files::Placed(Ok(place)))] => {
                    dialog.place.is_some() && is_place && *place == *one
                }
                [Event::Files(Files::Placed(Err(NoFiles::Failed(_))))] => {
                    dialog.place.is_some() && !is_place
                }
                _ => false,
            };
            assert!(is_right, "{dialog:?}: {heard:?}");
            assert!(!picking.is_for_place());
        }
    }
}
