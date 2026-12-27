//! The dialog that lists, adds, and removes tool rules.

use crate::support::Frame;
use crate::support::chat::{happened, the_events};
use crate::support::states::{at, run};
use crate::support::{PSYOPS, ROOT, SHARE, TAPES, TOUR, World, context, gone, refusal, silence};
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::events::{Happening, Put};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::rules::{Effect, NewRule};
use mikoshi_state::command::{Change, Command, Refusal, RuleEdit, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request, Wait};
use mikoshi_state::rules::{Call, RuleBody, Standing, decide};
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
    let deny = Command::EditRule(RuleEdit::Effect(Effect::Deny));
    world.run(&mut state, deny);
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

/// The next rule is another one, so nothing of the last is taken for it: least of all that its calls run unasked.
#[test]
fn the_next_rule_starts_with_nothing_chosen() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let edit = |edit: RuleEdit| Command::EditRule(edit);
    let tool = || edit(RuleEdit::Tool("start_subagent".to_owned()));
    let deny = || edit(RuleEdit::Effect(Effect::Deny));
    let target = || edit(RuleEdit::Target(context(TOUR)));
    for command in [tool(), deny(), target()] {
        world.run(&mut state, command);
    }
    let add = confirm(&state).unwrap();
    world.run(&mut state, add);
    let missing = |text: &str| Err(Refusal::Unfinished(text.to_owned()));
    assert_eq!(confirm(&state), missing("Choose a tool."));
    world.run(&mut state, tool());
    let effect = "Choose what becomes of its calls.";
    assert_eq!(confirm(&state), missing(effect));
    world.run(&mut state, deny());
    assert_eq!(confirm(&state), missing("Choose a context."));
    world.run(&mut state, target());
    // The same rule to the word, which is said, since what is told over it may be of another one.
    let rule = "The context has the rule deny start_subagent when target is tour already.";
    assert_eq!(confirm(&state), missing(rule));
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
    assert_eq!(state.trouble().unwrap(), "T: no.");
    assert_eq!(state.told(), ["T: no."]);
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
    run(
        &mut state,
        [tool("search"), edit(RuleEdit::Effect(Effect::Deny))],
    );
    let twice = "The context has the rule deny search already.".to_owned();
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
            Err(Refusal::Unfinished(why)) => why,
            other => panic!("{other:?}"),
        };
        assert!(held_back(&state).starts_with("Nobody knows yet"));
        state.settle_with(|request| Some(request.failed(silence())));
        assert_eq!(held_back(&state), "The rules have to be read again first.");
        state.take();
        run(&mut state, [Command::Reload]);
        world.settle(&mut state);
        if arrives {
            assert_eq!(state.trouble(), None);
            let taken = state.take();
            assert_eq!(taken.told, ["The rule deny search was added."]);
            let tool = Focus::Dialog(InDialog::Tool);
            assert_eq!(taken.focus, Some(tool), "as after any add");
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
    assert_eq!(state.told(), ["The rule ask extract was removed."]);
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

fn notices(state: &State) -> Vec<String> {
    let notices = state.notices();
    notices.iter().map(|it| it.1.text.clone()).collect()
}

fn remove_first(world: &World) -> Command {
    let id = world.chats.borrow().rules[0].id;
    Command::Change(Change::RemoveRule(context(PSYOPS), id))
}

/// The service says of a rule that isn't there only that. It may have been this client's own first press that removed it, or
/// the context may have taken it along.
#[test]
fn a_rule_that_is_not_there_is_said_to_be_gone_and_by_nobody_in_particular() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let remove = remove_first(&world);
    let id = world.chats.borrow().rules[0].id;
    world.chats.borrow_mut().remove_rule(id);
    world.run(&mut state, remove);
    let said = "That rule was gone already.";
    assert_eq!(state.trouble().as_deref(), Some(said));

    // Pressed again before the rules were read, after an answer that was lost: it was this client's own.
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let remove = remove_first(&world);
    run(&mut state, [remove.clone()]);
    lose_answer(&world, &mut state, true);
    run(&mut state, [remove]);
    state.take();
    world.settle(&mut state);
    assert_eq!(state.trouble(), None);
    assert_eq!(state.told(), ["Removed the rule ask extract."]);
    assert_eq!(notices(&state), [""; 0]);

    // The context went, and the rule with it.
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    run(&mut state, [remove_first(&world)]);
    state.take();
    state.settle_with(|request| match request {
        Request::Change(..) | Request::Rules(_) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    assert!(state.dialog_is_over());
    assert_eq!(state.told()[0], said);
}

/// Each change whose answer was lost is followed to its end, whatever is sent or lost after it.
#[test]
fn what_became_of_each_change_in_doubt_is_told_by_the_rule() {
    let added = "The rule deny search was added.".to_owned();
    // Another change's answer is lost too.
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add]);
    lose_answer(&world, &mut state, true);
    run(&mut state, [remove_first(&world)]);
    lose_answer(&world, &mut state, false);
    assert_eq!(notices(&state).len(), 2, "{:?}", notices(&state));
    state.take();
    world.settle(&mut state);
    let kept = "No answer came, but the rule ask extract is still on the context, so it wasn't removed. You can try again.";
    let told = state.told();
    assert!(told.contains(&added), "{told:?}");
    assert!(told.contains(&kept.to_owned()), "{told:?}");
    assert_eq!(state.trouble().as_deref(), Some(kept));
    assert_eq!(notices(&state), [kept]);

    // Another change is sent and done.
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add]);
    lose_answer(&world, &mut state, true);
    state.take();
    world.run(&mut state, remove_first(&world));
    let told = state.told();
    assert!(told.contains(&added), "{told:?}");
    assert_eq!(notices(&state), [""; 0]);

    // The context it is about is moved away, so that the dialog says something else.
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let deny = RuleEdit::Effect(Effect::Deny);
    let target = RuleEdit::Target(context(TOUR));
    for command in [tool("start_subagent"), edit(deny), edit(target)] {
        world.run(&mut state, command);
    }
    let add = confirm(&state).unwrap();
    run(&mut state, [add]);
    lose_answer(&world, &mut state, true);
    let tour = context(TOUR).to_string();
    world.store.contexts.delete(&tour, 0).unwrap();
    let events = the_events(&state);
    let deleted = Happening::ContextDeleted(context(TOUR));
    state.hear(&events, happened(deleted));
    state.take();
    state.settle_with(|request| match request {
        Request::Rules(_) => None,
        _ => world.answer(request),
    });
    assert!(state.trouble().unwrap().contains("isn't there any more"));
    world.settle(&mut state);
    let told = state.told();
    let added = "The rule deny start_subagent when target is tour was added.".to_owned();
    assert!(told.contains(&added), "{told:?}");
}

/// The dialog may be closed, and the person elsewhere: the rules are read all the same, and the notice says what came of it.
#[test]
fn a_change_in_doubt_is_followed_once_its_dialog_is_closed() {
    for arrives in [true, false] {
        let world = World::new();
        let mut state = world.open(&at(PSYOPS));
        let add = writing(&world, &mut state);
        run(&mut state, [add, Command::Close]);
        lose_answer(&world, &mut state, arrives);
        assert!(notices(&state)[0].contains("may have been done"));
        run(
            &mut state,
            [Command::Open(Location::Context(context(TOUR)))],
        );
        state.take();
        world.settle(&mut state);
        let said = if arrives {
            assert_eq!(notices(&state), [""; 0]);
            "The rule deny search was added."
        } else {
            let said = "No answer came, but the rule deny search isn't on the context, so it wasn't added. You can try again.";
            assert_eq!(notices(&state), [said]);
            said
        };
        assert!(state.told().contains(&said.to_owned()));
    }
}

/// The cases of the service's own tests of its order: `TestRulesDecide` in `sdk/agent/test/policy_test.go`, where every rule is
/// on one context, and `TestService_PolicyComposesThePathsRules` in `domain/chat/test/rules_test.go`. Its call with a number
/// is left out, since a rule holds text alone.
#[test]
fn rules_decide_in_the_services_order() {
    use Effect::{Allow, Ask, Deny};
    type On = (usize, &'static str, &'static [&'static str], Effect);
    let q = |effect, values| -> On { (0, "read", values, effect) };
    let on = |above, effect, values| -> On { (above, "read", values, effect) };
    let cases: Vec<(&str, Vec<On>, Option<Effect>)> = vec![
        ("allow", vec![q(Allow, &[])], Some(Allow)),
        ("deny", vec![q(Deny, &[])], Some(Deny)),
        ("ask", vec![q(Ask, &[])], Some(Ask)),
        ("default", vec![], None),
        (
            "deny wins",
            vec![q(Allow, &[]), q(Ask, &[]), q(Deny, &["a"])],
            Some(Deny),
        ),
        (
            "ask over allow",
            vec![q(Allow, &[]), q(Ask, &[])],
            Some(Ask),
        ),
        (
            "ask over allow, both keyed",
            vec![q(Allow, &["a"]), q(Ask, &["a", "b"])],
            Some(Ask),
        ),
        (
            "keyed allow over whole-tool ask",
            vec![q(Ask, &[]), q(Allow, &["a"])],
            Some(Allow),
        ),
        (
            "keyed ask over whole-tool allow",
            vec![q(Ask, &["a"]), q(Allow, &[])],
            Some(Ask),
        ),
        (
            "whole-tool deny over keyed allow",
            vec![q(Allow, &["a"]), q(Deny, &[])],
            Some(Deny),
        ),
        (
            "a missed keyed allow leaves the ask",
            vec![q(Ask, &[]), q(Allow, &["b"])],
            Some(Ask),
        ),
        ("value misses", vec![q(Deny, &["b", "c"])], None),
        ("other tool", vec![(0, "fetch", &[], Deny)], None),
        (
            "a deny at an ancestor beats a nearer allow",
            vec![on(0, Allow, &[]), on(2, Deny, &["a"])],
            Some(Deny),
        ),
        (
            "the nearest allow beats an ancestor's ask",
            vec![on(1, Allow, &[]), on(2, Ask, &[])],
            Some(Allow),
        ),
        (
            "the nearest ask beats an ancestor's allow",
            vec![on(0, Ask, &["a"]), on(1, Allow, &[])],
            Some(Ask),
        ),
        (
            "a keyed allow does not reach past the nearest context",
            vec![on(0, Ask, &[]), on(1, Allow, &["a"])],
            Some(Ask),
        ),
        (
            "a rule whose values miss the call does not decide it",
            vec![on(0, Deny, &["b"]), on(1, Ask, &[])],
            Some(Ask),
        ),
    ];
    for (name, rules, expected) in cases {
        let rules: Vec<(usize, NewRule)> = rules
            .into_iter()
            .map(|(above, tool, values, effect)| {
                let values: Vec<String> = values.iter().map(ToString::to_string).collect();
                let only = (!values.is_empty()).then(|| ("item_id".to_owned(), values));
                let tool = tool.to_owned();
                (above, NewRule { tool, only, effect })
            })
            .collect();
        let standing: Vec<Standing<'_>> = rules
            .iter()
            .map(|(above, rule)| Standing {
                above: *above,
                rule: RuleBody::from(rule),
            })
            .collect();
        let call = |with| Call { tool: "read", with };
        let decider = decide(&standing, &call(Some(("item_id", "a"))));
        let effect = decider.map(|at| rules[at].1.effect.clone());
        assert_eq!(effect, expected, "{name}");
        // "argument absent": such a call is told by no value.
        let keyed = |at: usize| rules[at].1.only.is_some();
        assert!(!decide(&standing, &call(None)).is_some_and(keyed), "{name}");
    }
}

/// A person who adds "Allow without asking" where the context asks for the same calls changes nothing, and is told which rule
/// stands in the way.
#[test]
fn a_rule_that_would_not_decide_names_the_one_that_does() {
    use Effect::{Allow, Ask, Deny};
    // A rule on every search is written with no target, one on a sub-agent with one.
    let search = |effect: Effect| NewRule {
        tool: "search".to_owned(),
        only: None,
        effect,
    };
    let agent = |effect: Effect, target: Option<u32>| {
        let only = target.map(|it| ("target".to_owned(), vec![context(it).to_string()]));
        let tool = "start_subagent".to_owned();
        NewRule { tool, only, effect }
    };
    let tour = Some(TOUR);
    // The rule there is, by the context it is on, the one written, and what stands in its way.
    let cases = [
        (
            PSYOPS,
            search(Ask),
            search(Allow),
            Some(("ask search", None)),
        ),
        (PSYOPS, search(Allow), search(Ask), None),
        (PSYOPS, search(Allow), search(Deny), None),
        (
            PSYOPS,
            search(Deny),
            search(Ask),
            Some(("deny search", None)),
        ),
        (SHARE, search(Ask), search(Allow), None),
        (
            SHARE,
            search(Deny),
            search(Allow),
            Some(("deny search", Some("share"))),
        ),
        // The same again, which is as good as nothing while that one is there.
        (
            SHARE,
            search(Deny),
            search(Deny),
            Some(("deny search", Some("share"))),
        ),
        (PSYOPS, search(Ask), agent(Allow, tour), None),
        (PSYOPS, agent(Ask, None), agent(Allow, tour), None),
        (
            PSYOPS,
            agent(Ask, tour),
            agent(Allow, tour),
            Some(("ask start_subagent when target is tour", None)),
        ),
        (PSYOPS, agent(Ask, Some(SHARE)), agent(Allow, tour), None),
        (
            SHARE,
            agent(Deny, None),
            agent(Allow, tour),
            Some(("deny start_subagent", Some("share"))),
        ),
        (SHARE, agent(Deny, Some(SHARE)), agent(Allow, tour), None),
    ];
    for (on, there, new, expected) in cases {
        let world = World::new();
        world.chats.borrow_mut().rules.clear();
        world.chats.borrow_mut().add_rule(context(on), &there);
        let mut state = world.open(&at(PSYOPS));
        world.run(&mut state, Command::Begin(Task::EditRules));
        world.run(&mut state, tool(&new.tool));
        world.run(&mut state, edit(RuleEdit::Effect(new.effect.clone())));
        if new.only.is_some() {
            world.run(&mut state, edit(RuleEdit::Target(context(TOUR))));
        }
        let add = confirm(&state);
        assert!(add.is_ok(), "it can be added all the same: {add:?}");
        let outdone = state.dialog().unwrap().rule_outdone();
        let named = outdone.map(|it| (it.rule.to_string(), it.on));
        let named = named.as_ref();
        let named = named.map(|(rule, on)| (rule.as_str(), on.as_deref()));
        assert_eq!(named, expected, "{there:?}: {new:?}");
    }
}

/// A rule whose entry can't be read any more is on the context still, and nobody is told that it went.
#[test]
fn a_rule_that_turns_unreadable_is_not_said_to_be_removed() {
    for has_id in [true, false] {
        let world = World::new();
        let mut state = world.open(&at(PSYOPS));
        world.run(&mut state, Command::Begin(Task::EditRules));
        let id = world.chats.borrow().rules[0].id;
        let spoilt = |request: &Request| {
            let answer = world.answer(request)?;
            let Answer::Rules(ruled) = answer else {
                return Some(answer);
            };
            let mut ruled = ruled.unwrap();
            ruled.rules.own[0] = Err(Unreadable {
                id: has_id.then_some(id),
                reason: "missing field `tool`".to_owned(),
            });
            Some(Answer::Rules(Box::new(Ok(ruled))))
        };
        let events = the_events(&state);
        let changed = Happening::Rules(context(PSYOPS));
        state.hear(&events, happened(changed));
        state.settle_with(spoilt);
        let rows = state.dialog().unwrap().rule_rows().unwrap();
        let rows: Vec<(bool, bool)> = rows
            .iter()
            .map(|it| (it.rule.is_ok(), it.is_gone))
            .collect();
        assert_eq!(rows, [(false, false)], "{has_id}");
    }
}

/// The rules were read before the change came in: once the service tells of it, they are read again, dialog or none.
#[test]
fn a_change_that_comes_in_late_is_learnt_when_the_service_tells_of_it() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add, Command::Close]);
    let late = sent(&state);
    lose_answer(&world, &mut state, false);
    let events = the_events(&state);
    let changed = || happened(Happening::Rules(context(PSYOPS)));
    // It is told of while the rules that don't have it yet are on their way.
    let stale = {
        let mut waits = state.waits_for().into_iter();
        let read = waits.find(|it| matches!(it.request, Request::Rules(_)));
        let read = read.unwrap();
        (read.clone(), world.answer(&read.request).unwrap())
    };
    assert!(world.answer(&late.request).is_some());
    state.hear(&events, changed());
    state.answer(&stale.0, stale.1);
    state.take();
    world.settle(&mut state);
    assert_eq!(state.told(), ["The rule deny search was added."]);
    assert_eq!(notices(&state), [""; 0]);
    state.hear(&events, changed());
    assert_eq!(state.waits_for(), [], "nothing is in doubt any more");
}

/// What a refusal of the second try says nothing of is the first, and what a context takes along is said by its rule.
#[test]
fn a_change_in_doubt_stays_so_until_something_says_what_became_of_it() {
    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    world.run(&mut state, Command::Begin(Task::EditRules));
    let remove = remove_first(&world);
    run(&mut state, [remove.clone()]);
    lose_answer(&world, &mut state, true);
    run(&mut state, [remove]);
    let again = sent(&state);
    state.answer(&again, again.request.failed(refusal(403, "no")));
    let said = state.trouble().unwrap();
    assert!(said.contains("may have been done"), "{said}");
    state.take();
    world.settle(&mut state);
    assert_eq!(state.told(), ["The rule ask extract was removed."]);

    let world = World::new();
    let mut state = world.open(&at(PSYOPS));
    let add = writing(&world, &mut state);
    run(&mut state, [add, Command::Close]);
    lose_answer(&world, &mut state, false);
    state.take();
    state.settle_with(|request| match request {
        Request::Rules(_) => Some(request.failed(gone())),
        _ => world.answer(request),
    });
    let said = "The context of the rule deny search is gone, and its rules with it.";
    assert!(state.told().contains(&said.to_owned()));
    assert_eq!(notices(&state), [""; 0]);
}

/// None is added by a list that is old: another person may have added the same since, and the service would add it twice.
#[test]
fn the_rules_that_were_read_stay_while_the_service_is_away_and_none_is_added_by_them() {
    let world = World::new();
    for (why, stays) in [
        (silence(), true),
        (refusal(503, "it restarts"), true),
        (refusal(403, "not yours"), false),
    ] {
        let mut state = world.open(&at(PSYOPS));
        let add = writing(&world, &mut state);
        let before = own(&state);
        run(&mut state, [Command::Reload]);
        assert_eq!(confirm(&state), Ok(add.clone()), "{why}: read behind it");
        state.settle_with(|it| match it {
            Request::Rules(_) => Some(it.failed(why.clone())),
            _ => world.answer(it),
        });
        let Some(Dialog::Rules { read, .. }) = state.dialog() else {
            panic!("{:?}", state.dialog());
        };
        assert_eq!(read.error(), Some(&why));
        assert_eq!(read.shown().is_some(), stays, "{why}");
        let tool = state.control(&Focus::Dialog(InDialog::Tool));
        assert_eq!(tool.is_some(), stays, "{why}");
        let held_back = if stays {
            "The rules have to be read again first."
        } else {
            "The rules aren't read yet."
        };
        let held_back = Err(Refusal::Unfinished(held_back.to_owned()));
        assert_eq!(confirm(&state), held_back, "{why}");
        run(&mut state, [Command::Reload]);
        assert_eq!(
            confirm(&state),
            held_back,
            "{why}: another try makes it no newer"
        );
        world.settle(&mut state);
        assert_eq!((own(&state), confirm(&state)), (before, Ok(add)), "{why}");
    }
}
