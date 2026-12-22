//! Every place a session cites, and the answers to save.

use crate::support;

use crate::support::Frame;
use crate::support::chat::{
    chat_path, committed, ended, hear, here, plain, posts, quiet, say, text, took,
};
use crate::support::states::{at, run};
use crate::support::{ANALYSIS, PLAIN, PSYOPS, World, item};
use mikoshi_domain::chat::answer::Ending;
use mikoshi_fixture::answers::PDF;
use mikoshi_fixture::chat::{answered, asked, turn};
use mikoshi_state::command::{Command, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Names, Request};
use mikoshi_state::state::State;

fn rows(state: &State) -> Vec<Focus> {
    let is_row = |it: &Focus| {
        matches!(
            it,
            Focus::Dialog(InDialog::Occurrence(_) | InDialog::Answer(_))
        )
    };
    state.controls().into_iter().filter(is_row).collect()
}

fn labels(state: &State) -> Vec<String> {
    let rows = rows(state).into_iter();
    rows.filter_map(|it| Some(state.control(&it)?.label))
        .collect()
}

/// A turn that cites these items by these handles.
fn citing(seq: u32, cited: &[(&str, String)]) -> String {
    let cited = cited.iter().map(|(handle, item)| {
        let at = mikoshi_fixture::answers::occurrence(item, "output");
        // The service may name a place twice.
        format!(r#"{{"handle":"{handle}","occurrences":[{at},{at}]}}"#)
    });
    let cited: Vec<_> = cited.collect();
    let cited = format!(r#""citations":[{}]"#, cited.join(","));
    turn(seq, &[asked("a"), answered("b")]).replace(r#""citations":[]"#, &cited)
}

#[test]
fn every_place_that_is_cited_is_listed_by_its_handle() {
    let world = World::new();
    {
        let at = |item, start| {
            let at = mikoshi_fixture::answers::occurrence(item, "output");
            let (before, rest) = at.split_once(r#""start":"#).unwrap();
            let (_, after) = rest.split_once(',').unwrap();
            format!(r#"{before}"start":{start},{after}"#)
        };
        let other = item(PLAIN).to_string();
        let cited = format!(
            r#""citations":[{{"handle":"h1","occurrences":[{},{}]}},{{"handle":"h2","occurrences":[{}]}}]"#,
            at(PDF, 0),
            at(&other, 1),
            at(PDF, 2),
        );
        let cites = turn(1, &[asked("a"), answered("b")]).replace(r#""citations":[]"#, &cited);
        world.keeps(plain(), |held| held.turns = vec![cites]);
    }
    let mut state = world.open(&chat_path(plain()));
    run(&mut state, [Command::Begin(Task::Citations)]);
    let waits = state.waits_for();
    let pdf = PDF.parse().unwrap();
    assert_eq!(waits[0].request, Request::Cited(vec![pdf, item(PLAIN)]));
    let names = Names {
        contexts: Vec::new(),
        items: vec![(item(PLAIN), "notes".to_owned())],
    };
    state.answer(&waits[0], Answer::Names(names));
    assert_eq!(
        state.waits_for(),
        [],
        "a name that can't be read isn't asked for again"
    );
    let labels = labels(&state);
    assert_eq!(labels.len(), 3);
    let places = state.occurrences().into_iter();
    let listed: Vec<_> = labels
        .iter()
        .zip(places)
        .map(|(label, (handle, at))| (handle, label.as_str(), at.span.start))
        .collect();
    assert_eq!(listed, [("h1", PDF, 0), ("h1", "notes", 1), ("h2", PDF, 2)]);
    let link = state.control(&rows(&state)[1]);
    let open = link.unwrap().kind.click().cloned().unwrap().unwrap();
    world.run(&mut state, open);
    let item = format!("{}/items/{}", at(PSYOPS), item(PLAIN));
    assert_eq!(state.location(), Location::read(&item));
    assert!(state.dialog().is_none());
}

/// The focus is on a row by its name, so a name that came to mean another row would take the person there.
#[test]
fn a_cited_place_keeps_its_name_when_more_is_cited_before_it() {
    let world = World::new();
    let [first, second] = [ANALYSIS, PLAIN].map(|number| item(number).to_string());
    let one = citing(1, &[("h1", first.clone())]);
    world.keeps(plain(), |held| held.turns = vec![one]);
    let mut state = world.open(&chat_path(plain()));
    run(&mut state, [say(here(plain()), "next")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started]);
    world.run(&mut state, Command::Begin(Task::Citations));
    let place = rows(&state);
    assert_eq!(place.len(), 1, "each place once");
    let row = state.control(&place[0]);
    let two = citing(1, &[("h2", second), ("h1", first)]);
    world.keeps(plain(), |held| held.turns = vec![two]);
    hear(&mut state, &post, [ended(Ending::Done)]);
    world.settle(&mut state);
    let now = rows(&state);
    assert_eq!(now.len(), 2);
    assert_eq!((&now[1], state.control(&now[1])), (&place[0], row));
}

#[test]
fn the_answers_are_listed_and_one_is_saved_from_there() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [Command::Begin(Task::Answers)]);
    assert_eq!(labels(&state), ["Save answer 2: A ghost."]);
    run(&mut state, [Command::Begin(Task::SaveAnswer(2))]);
    let save = state.dialog().unwrap().command(state.zone()).unwrap();
    world.run(&mut state, save);
    let told = state.told();
    let name = support::detail(item(ANALYSIS)).item.name;
    assert_eq!(told, [format!("Saved {name}.")]);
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
    let save = |seq| Command::Begin(Task::SaveAnswer(seq));
    assert_eq!(state.check(&save(2)), Err(Refusal::NotThere));
    run(&mut state, [Command::Begin(Task::Answers)]);
    assert_eq!(labels(&state).len(), 1);
    hear(&mut state, &post, [ended(Ending::Done)]);
    // Someone else's turn came between.
    world.keeps(plain(), |held| {
        held.turns.push(turn(2, &[asked("theirs"), answered("no")]));
        held.turns.push(turn(3, &[asked("next"), answered("well")]));
    });
    world.settle(&mut state);
    assert_eq!(
        labels(&state)[1..],
        ["Save answer 2: no", "Save answer 3: well"]
    );
}
