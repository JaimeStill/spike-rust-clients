//! The dialog that lists, adds, and removes tool rules.

use crate::support::Frame;
use crate::support::chat::{happened, the_events};
use crate::support::states::{at, run};
use crate::support::{PSYOPS, ROOT, SHARE, TAPES, TOUR, World, context, gone, refusal, silence};
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_state::command::{Change, Command, Refusal, RuleEdit, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::request::{Request, Wait};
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
    own.map(|rule| ruled.words(rule).to_string()).collect()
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
    run(&mut state, [tool("search")]);
    // To allow is to be asked no more, so nothing is chosen for a person.
    assert_eq!(
        confirm(&state),
        missing("Choose what becomes of its calls.")
    );
    run(
        &mut state,
        [Command::EditRule(RuleEdit::Effect(Effect::Deny))],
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
    assert_eq!(taken.told, ["Added the rule deny search."]);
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
    world.run(&mut state, add);
    let missing = |text: &str| Err(Refusal::Unfinished(text.to_owned()));
    assert_eq!(confirm(&state), missing("Choose a tool."));
    world.run(&mut state, tool());
    assert_eq!(confirm(&state), missing("Choose a context."));
    world.run(&mut state, target());
    // The same rule to the word, which its effect makes it.
    assert_eq!(
        confirm(&state),
        missing("The context has this rule already.")
    );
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
    assert_eq!(state.told(), ["Removed the rule ask extract."]);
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

fn edit(edit: RuleEdit) -> Command {
    Command::EditRule(edit)
}

fn tool(name: &str) -> Command {
    edit(RuleEdit::Tool(name.to_owned()))
}

/// Opens the dialog and writes a rule that denies the search in it, which it returns how to add.
fn writing(world: &World, state: &mut State) -> Command {
    world.run(state, Command::Begin(Task::EditRules));
    run(
        state,
        [tool("search"), edit(RuleEdit::Effect(Effect::Deny))],
    );
    match confirm(state) {
        Ok(add) => add,
        Err(refusal) => panic!("{refusal:?}"),
    }
}

/// The change that is under way.
fn sent(state: &State) -> Wait {
    let mut waits = state.waits_for().into_iter();
    match waits.find(|it| matches!(it.request, Request::Change(..))) {
        Some(sent) => sent,
        None => panic!("{:?}", state.waits_for()),
    }
}

/// Has the change's answer lost, after `arrives` says whether the service did it. Nothing is read meanwhile.
fn lose_answer(world: &World, state: &mut State, arrives: bool) {
    let sent = sent(state);
    if arrives {
        assert!(world.answer(&sent.request).is_some());
    }
    state.answer(&sent, sent.request.failed(silence()));
}

/// Each row of the list, with whether it went.
fn rows(state: &State) -> Vec<(String, bool)> {
    let Some(dialog @ Dialog::Rules { read, .. }) = state.dialog() else {
        panic!("{:?}", state.dialog());
    };
    let rows = dialog.rule_rows().into_iter().flatten();
    let words = rows.filter_map(|row| {
        let words = read.shown()?.words(row.rule.ok()?);
        Some((words.to_string(), row.is_gone))
    });
    words.collect()
}

fn held(world: &World) -> usize {
    world.chats.borrow().rules.len()
}

/// The service takes the same rule twice, so a press that comes late, and the same rule written again, are stopped here.
#[test]
fn a_rule_is_added_once_however_often_it_is_asked_for() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    let before = held(&world);
    run(&mut state, [add.clone()]);
    assert_eq!(confirm(&state), Err(Refusal::Busy));
    assert_eq!(state.check(&add), Err(Refusal::Busy));
    world.settle(&mut state);
    assert_eq!(state.check(&add), Err(Refusal::Covered));
    run(&mut state, [tool("search")]);
    let twice = "The context has this rule already.".to_owned();
    assert_eq!(confirm(&state), Err(Refusal::Unfinished(twice)));
    run(&mut state, [edit(RuleEdit::Effect(Effect::Ask))]);
    assert!(confirm(&state).is_ok(), "another effect is another rule");
    assert_eq!(held(&world), before + 1);
}

/// Until the rules are read again nobody knows whether it was added, and the service would add it twice.
#[test]
fn a_rule_whose_answer_was_lost_is_looked_for_before_another_is_added() {
    for arrives in [true, false] {
        let world = World::new();
        let mut state = world.open(&at(PSYOPS));
        let add = writing(&world, &mut state);
        let before = held(&world);
        run(&mut state, [add.clone()]);
        lose_answer(&world, &mut state, arrives);
        assert!(state.trouble().unwrap().contains("may have been done"));
        let held_back = |state: &State| match confirm(state) {
            Err(Refusal::Unfinished(why)) => why.starts_with("Nobody knows yet"),
            _ => false,
        };
        assert!(held_back(&state), "{:?}", confirm(&state));
        state.settle_with(|request| Some(request.failed(silence())));
        assert!(held_back(&state), "the rules couldn't be read");
        state.take();
        run(&mut state, [Command::Reload]);
        world.settle(&mut state);
        if arrives {
            assert_eq!(state.trouble(), None);
            assert_eq!(state.told(), ["The rule was added."]);
            let next = Refusal::Unfinished("Choose a tool.".to_owned());
            assert_eq!(confirm(&state), Err(next));
        } else {
            let said = state.trouble().unwrap();
            assert!(said.contains("wasn't added"), "{said}");
            assert_eq!(state.told(), [said]);
            assert_eq!(confirm(&state), Ok(add.clone()), "what was written stays");
            world.run(&mut state, add);
        }
        assert_eq!(held(&world), before + 1);
    }
}

/// The answer comes to the dialog that asked. What is written in the next one, on the same context, is another rule.
#[test]
fn an_answer_that_comes_after_its_dialog_leaves_the_next_one_as_it_is() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add]);
    let sent = sent(&state);
    run(
        &mut state,
        [Command::Close, Command::Begin(Task::EditRules)],
    );
    state.settle_with(|request| match request {
        Request::Change(..) => None,
        _ => world.answer(request),
    });
    run(
        &mut state,
        [tool("extract"), edit(RuleEdit::Effect(Effect::Deny))],
    );
    state.take();
    world.give(&mut state, &sent);
    let taken = state.take();
    assert_eq!(taken.told, ["Added the rule deny search."]);
    assert_eq!(taken.focus, None);
    world.settle(&mut state);
    assert_eq!(own(&state), ["ask extract", "deny search"]);
    let Ok(Command::Change(Change::AddRule(_, rule))) = confirm(&state) else {
        panic!("{:?}", confirm(&state));
    };
    assert_eq!(rule.tool, "extract");
}

/// Once the dialog is closed a notice says that it failed, and of which rule.
#[test]
fn a_rule_that_fails_once_its_dialog_is_closed_is_named_in_a_notice() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add, Command::Close]);
    lose_answer(&world, &mut state, false);
    let notices: Vec<_> = state.notices().iter().map(|it| it.1.text.clone()).collect();
    assert_eq!(notices.len(), 1);
    let said = "Adding the rule deny search: No answer came, so it may have been done";
    assert!(notices[0].starts_with(said), "{notices:?}");
}

/// A second press comes late, and lands on what is there by then: the same row, whose button does nothing any more, and never
/// the next rule's.
#[test]
fn a_rule_that_went_keeps_its_row_and_its_button_removes_nothing() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    for tool in ["search", "start_subagent"] {
        let rule = NewRule {
            tool: tool.to_owned(),
            only: None,
            effect: Effect::Allow,
        };
        world.chats.borrow_mut().add_rule(context(PSYOPS), &rule);
    }
    world.run(&mut state, Command::Begin(Task::EditRules));
    let ids: Vec<_> = {
        let rows = state.dialog().unwrap().rule_rows().unwrap().into_iter();
        rows.map(|row| row.rule.unwrap().id).collect()
    };
    let button = |id| Focus::Dialog(InDialog::RemoveRule(id));
    let press = |state: &State, id| {
        let control = state.control(&button(id)).unwrap();
        control.kind.click().cloned().unwrap()
    };
    let listed = |gone: [bool; 3]| {
        let words = ["ask extract", "allow search", "allow start_subagent"];
        let listed = words.map(str::to_owned).into_iter().zip(gone);
        listed.collect::<Vec<_>>()
    };
    let remove = press(&state, ids[0]).unwrap();
    run(&mut state, [remove.clone()]);
    for id in &ids {
        assert_eq!(press(&state, *id), Err(Refusal::Busy));
    }
    let sent = sent(&state);
    world.give(&mut state, &sent);
    // At once, before the rest is read again, and afterwards.
    for _ in 0..2 {
        assert_eq!(rows(&state), listed([true, false, false]));
        assert_eq!(press(&state, ids[0]), Err(Refusal::RuleGone));
        assert!(state.check(&remove).is_err());
        world.settle(&mut state);
    }
    // And so does one that another client removes, while the person is about to press its button.
    world.chats.borrow_mut().remove_rule(ids[1]);
    let events = the_events(&state);
    state.hear(&events, happened(Happening::Rules(context(PSYOPS))));
    world.settle(&mut state);
    assert_eq!(rows(&state), listed([true, true, false]));
    assert_eq!(press(&state, ids[1]), Err(Refusal::RuleGone));
    assert!(press(&state, ids[2]).is_ok());

    // One that is added comes last, and a dialog opened anew lists what there is.
    let rule = NewRule {
        tool: "extract".to_owned(),
        only: None,
        effect: Effect::Deny,
    };
    world.chats.borrow_mut().add_rule(context(PSYOPS), &rule);
    state.hear(&events, happened(Happening::Rules(context(PSYOPS))));
    world.settle(&mut state);
    let last = ("deny extract".to_owned(), false);
    let all: Vec<_> = listed([true, true, false])
        .into_iter()
        .chain([last])
        .collect();
    assert_eq!(rows(&state), all);
    run(&mut state, [Command::Close]);
    world.run(&mut state, Command::Begin(Task::EditRules));
    assert_eq!(own(&state), ["allow start_subagent", "deny extract"]);
    assert_eq!(rows(&state).len(), 2);
}

/// The service refuses to remove what isn't there, which is what the person wanted. Its answer lost, the rules are read to
/// know.
#[test]
fn a_rule_that_was_gone_already_is_said_to_be_and_one_in_doubt_is_looked_for() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let id = world.chats.borrow().rules[0].id;
    let remove = Command::Change(Change::RemoveRule(context(PSYOPS), id));
    run(&mut state, [remove.clone()]);
    lose_answer(&world, &mut state, false);
    state.take();
    world.settle(&mut state);
    let said = state.trouble().unwrap();
    assert!(said.contains("wasn't removed"), "{said}");
    assert_eq!(rows(&state), [("ask extract".to_owned(), false)]);

    run(&mut state, [remove.clone()]);
    lose_answer(&world, &mut state, true);
    state.take();
    world.settle(&mut state);
    assert_eq!(state.trouble(), None);
    assert_eq!(state.told(), ["The rule was removed."]);
    assert_eq!(rows(&state), [("ask extract".to_owned(), true)]);

    let mut state = world.open(&at(PSYOPS));
    let rule = NewRule {
        tool: "search".to_owned(),
        only: None,
        effect: Effect::Allow,
    };
    let id = world.chats.borrow_mut().add_rule(context(PSYOPS), &rule).id;
    world.run(&mut state, Command::Begin(Task::EditRules));
    world.chats.borrow_mut().remove_rule(id);
    let remove = Command::Change(Change::RemoveRule(context(PSYOPS), id));
    run(&mut state, [remove]);
    state.settle_with(|request| match request {
        Request::Change(..) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    let said = state.trouble().unwrap();
    assert!(said.contains("gone already"), "{said}");
    assert_eq!(rows(&state), [("allow search".to_owned(), true)]);
}

/// What was refused is said until the person writes on, and what they wrote stays.
#[test]
fn a_refused_rule_stays_written_and_a_context_that_is_gone_takes_none() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add.clone()]);
    state.settle_with(|request| match request {
        Request::Change(..) => Some(request.failed(refusal(400, "unknown tool"))),
        _ => world.answer(request),
    });
    assert!(state.trouble().unwrap().contains("unknown tool"));
    assert_eq!(confirm(&state), Ok(add.clone()));
    run(&mut state, [edit(RuleEdit::Effect(Effect::Ask))]);
    assert_eq!(state.trouble(), None);

    let add = confirm(&state).unwrap();
    run(&mut state, [add]);
    state.settle_with(|request| match request {
        Request::Change(..) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    assert!(state.dialog_is_over());
    let said = state.trouble().unwrap();
    assert!(said.starts_with("share/psyops is gone"), "{said}");

    // Nothing was heard of it, and the rules' own read says it first.
    let mut state = world.open(&at(PSYOPS));
    run(&mut state, [Command::Begin(Task::EditRules)]);
    state.settle_with(|request| match request {
        Request::Rules(_) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    assert!(state.dialog_is_over(), "{:?}", state.trouble());
}

/// What the dialog says of the contexts above and of those that a rule names holds as others rename and move them.
#[test]
fn what_a_rule_is_on_and_about_is_called_as_it_is_now() {
    let world = World::new();
    let rule = |on: ContextId, about: Option<ContextId>| {
        let rule = NewRule {
            tool: "start_subagent".to_owned(),
            only: about.map(|it| ("target".to_owned(), vec![it.to_string()])),
            effect: Effect::Allow,
        };
        _ = world.chats.borrow_mut().add_rule(on, &rule);
    };
    rule(context(PSYOPS), Some(context(TOUR)));
    rule(context(PSYOPS), Some(context(77)));
    rule(ROOT, None);
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let gone = format!(
        "allow start_subagent when target is {} (gone, or can't be read)",
        context(77)
    );
    let about = |name: &str| format!("allow start_subagent when target is {name}");
    assert_eq!(
        own(&state),
        ["ask extract".to_owned(), about("tour"), gone.clone()]
    );
    let groups = |state: &State| -> Vec<(String, usize)> {
        let Some(Dialog::Rules { read, .. }) = state.dialog() else {
            panic!("{:?}", state.dialog());
        };
        let groups = read.shown().unwrap().groups().into_iter();
        groups.map(|it| (it.name, it.rules.len())).collect()
    };
    let expected = [("share".to_owned(), 1), ("root".to_owned(), 1)];
    assert_eq!(groups(&state), expected);

    let store = &world.store.contexts;
    store.rename(&context(TOUR).to_string(), "toured").unwrap();
    let events = the_events(&state);
    let put = |context, parent, how| Happening::ContextPut {
        context,
        parent: Some(parent),
        how,
    };
    state.hear(&events, happened(put(context(TOUR), ROOT, Put::Renamed)));
    world.settle(&mut state);
    assert_eq!(own(&state)[1], about("toured"));

    store.delete(&context(TOUR).to_string(), 0).unwrap();
    let deleted = Happening::ContextDeleted(context(TOUR));
    state.hear(&events, happened(deleted));
    world.settle(&mut state);
    let lost = format!("{} (gone, or can't be read)", context(TOUR));
    assert_eq!(own(&state)[1], about(&lost));

    // Moved, it has other rules above it, though no rule is on it or names it.
    let world = World::new();
    world.chats.borrow_mut().rules.clear();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let events = the_events(&state);
    for (moved, asks) in [(PSYOPS, true), (TAPES, false)] {
        let put = put(context(moved), ROOT, Put::Moved);
        state.hear(&events, happened(put));
        let waits = state.waits_for();
        let is_asked = waits
            .iter()
            .any(|it| matches!(it.request, Request::Rules(_)));
        assert_eq!(is_asked, asks, "{moved}");
        world.settle(&mut state);
    }
}
