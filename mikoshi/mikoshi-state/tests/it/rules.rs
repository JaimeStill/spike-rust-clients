//! The dialog that lists, adds, and removes tool rules.

use crate::support::Frame;
use crate::support::chat::{happened, the_events};
use crate::support::states::{at, run};
use crate::support::{PSYOPS, ROOT, SHARE, TOUR, World, context, refusal};
use mikoshi_domain::events::Happening;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_state::command::{Change, Command, Refusal, RuleEdit, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, rule_label};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::request::Request;
use mikoshi_state::state::State;
use mikoshi_state::tree::{RowKey, TreeId};

fn own(state: &State) -> Vec<String> {
    let Some(Dialog::Rules { read, .. }) = state.dialog() else {
        panic!("{:?}", state.dialog());
    };
    let Some(ruled) = read.shown() else {
        panic!("{read:?}");
    };
    let own = ruled.rules.own.iter().flatten();
    own.map(|rule| rule_label(rule, ruled)).collect()
}

fn confirm(state: &State) -> Result<Command, Refusal> {
    let confirm = state.place(&Focus::Dialog(InDialog::Confirm));
    let offer = confirm.kind.click().cloned();
    offer.unwrap_or(Err(Refusal::NotThere))
}

#[test]
fn rules_are_added_one_after_another_in_one_dialog() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    assert_eq!(own(&state), ["ask extract"]);
    let missing = |text: &str| Err(Refusal::Unfinished(text.to_owned()));
    assert_eq!(confirm(&state), missing("Choose a tool."));
    let tool = |name: &str| Command::EditRule(RuleEdit::Tool(name.to_owned()));
    assert_eq!(state.check(&tool("made up")), Err(Refusal::NotThere));
    run(
        &mut state,
        [
            tool("search"),
            Command::EditRule(RuleEdit::Effect(Effect::Deny)),
        ],
    );
    let expected = Command::Change(Change::AddRule(
        context(PSYOPS),
        NewRule {
            tool: "search".to_owned(),
            only: None,
            effect: Effect::Deny,
        },
    ));
    assert_eq!(confirm(&state), Ok(expected.clone()));
    world.run(&mut state, expected);
    let taken = state.take();
    assert_eq!(taken.told, ["Added a rule for search."]);
    assert_eq!(own(&state), ["ask extract", "deny search"]);
    assert_eq!(confirm(&state), missing("Choose a tool."));
    assert_eq!(taken.focus, Some(Focus::Dialog(InDialog::Tool)));

    assert!(state.tree(TreeId::Target).is_none());
    world.run(&mut state, tool("start_subagent"));
    assert_eq!(confirm(&state), missing("Choose a context."));
    let row = Focus::row(TreeId::Target, RowKey::Context(context(TOUR)));
    let Kind::Row { activate, .. } = state.place(&row).kind else {
        panic!("{:?}", state.place(&row));
    };
    world.run(&mut state, activate.unwrap().unwrap());
    let add = confirm(&state).unwrap();
    world.run(&mut state, add);
    let last = own(&state).pop().unwrap();
    assert_eq!(last, "deny start_subagent when target is tour");
}

/// The next rule is about another context, so what the last one was about isn't taken for it. What it does stays.
#[test]
fn the_next_rule_starts_with_no_tool_and_no_context() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let edit = |edit: RuleEdit| Command::EditRule(edit);
    let tool = || edit(RuleEdit::Tool("start_subagent".to_owned()));
    let deny = edit(RuleEdit::Effect(Effect::Deny));
    let target = || edit(RuleEdit::Target(context(TOUR)));
    for command in [tool(), deny, target()] {
        world.run(&mut state, command);
    }
    let add = confirm(&state).unwrap();
    world.run(&mut state, add.clone());
    let missing = |text: &str| Err(Refusal::Unfinished(text.to_owned()));
    assert_eq!(confirm(&state), missing("Choose a tool."));
    world.run(&mut state, tool());
    assert_eq!(confirm(&state), missing("Choose a context."));
    world.run(&mut state, target());
    assert_eq!(confirm(&state), Ok(add));
}

#[test]
fn a_rule_is_removed_by_the_context_it_is_on() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let rules = world.chats.borrow().rules.clone();
    let remove = |index: usize| Change::RemoveRule(context(PSYOPS), rules[index].id);
    let inherited = Command::Change(remove(1));
    assert_eq!(state.check(&inherited), Err(Refusal::Covered));
    let button = Focus::Dialog(InDialog::RemoveRule(rules[0].id));
    let control = state.control(&button).unwrap();
    assert_eq!(control.label, "Remove ask extract");
    let offer = control.kind.click().cloned().unwrap().unwrap();
    run(&mut state, [offer.clone()]);
    state.settle_with(|request| match request {
        Request::Change(..) => Some(request.failed(refusal(403, "no"))),
        _ => world.answer(request),
    });
    assert_eq!(state.trouble().unwrap(), "no");
    assert_eq!(state.told(), ["no"]);
    assert_eq!(own(&state), ["ask extract"]);
    world.run(&mut state, offer);
    assert_eq!(state.told(), ["Removed the rule."]);
    assert_eq!(own(&state), [""; 0]);
    assert!(state.dialog().is_some() && state.trouble().is_none());
}

#[test]
fn rules_others_change_show_while_one_is_being_written() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let tool = RuleEdit::Tool("search".to_owned());
    run(&mut state, [Command::EditRule(tool)]);
    let written = confirm(&state);
    world.chats.borrow_mut().rules.remove(0);
    let events = the_events(&state);
    state.hear(&events, happened(Happening::Rules(context(TOUR))));
    assert_eq!(state.waits_for(), []);
    for above in [context(PSYOPS), context(SHARE), ROOT] {
        state.hear(&events, happened(Happening::Rules(above)));
        assert_eq!(state.waits_for().len(), 1);
    }
    world.settle(&mut state);
    assert_eq!(own(&state), [""; 0]);
    assert_eq!(confirm(&state), written);
}
