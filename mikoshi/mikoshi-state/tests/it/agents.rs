//! The sub-agents of a session: who shows, how each stands, what it is called, and whom a message goes to.

use crate::support::chat::{
    agent, chat_path, committed, ended, hear, here, message, parse, paused, posts, quiet, said,
    say, text, took, waiting,
};
use crate::support::states::run;
use crate::support::{Frame, SHARE, TOUR, World, context, item};
use mikoshi_domain::chat::answer::{Ending, Update};
use mikoshi_domain::id::SubagentId;
use mikoshi_fixture::chat::{child, numbered, pending};
use mikoshi_state::command::{Command, Field, NoticeKey, Refusal};
use mikoshi_state::focus::{Act, Focus, InView};
use mikoshi_state::kit::controls::{Kind, SelectOption};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Listen, Request, Wait};
use mikoshi_state::state::State;

fn write(text: &str) -> Command {
    Command::Write(Field::Message, text.to_owned())
}

fn side(session: mikoshi_domain::id::SessionId, agent: SubagentId) -> Location {
    Location::read(&format!("{}?agent={agent}", chat_path(session)))
}

/// What the Send button does.
fn send(state: &State) -> Result<Command, Refusal> {
    match state.control(&Focus::View(InView::Send)).map(|it| it.kind) {
        Some(Kind::Button(offer)) => offer,
        other => panic!("{other:?}"),
    }
}

/// The agents there are to choose from, and which is.
fn agents(state: &State) -> (Vec<String>, Option<usize>) {
    match state.control(&Focus::View(InView::Agent)).map(|it| it.kind) {
        Some(Kind::Select { chosen, options }) => {
            (options.iter().map(SelectOption::said).collect(), chosen)
        }
        other => panic!("{other:?}"),
    }
}

fn finished() -> Heard {
    Heard::Update(Update::Finished {
        agent: agent(),
        status: parse("\"finished\""),
        item: Some(item(2)),
    })
}

/// Quiet's sub-agent works still, its side shows, and an answer is under way.
fn working(world: &World) -> (State, Listen) {
    world.chats.borrow_mut().stands(agent(), "running");
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started, took(61, "go")]);
    run(&mut state, [Command::Open(side(quiet(), agent()))]);
    let _ = state.told();
    (state, post)
}

#[test]
fn a_message_goes_to_the_agent_whose_side_shows_whichever_comes_to_show_before_it_is_sent() {
    let world = World::new();
    let mut state = world.open(&side(waiting(), paused()).to_string());
    run(&mut state, [write("to the side")]);
    let to_side = Command::Say(here(waiting()), message("to the side").to(Some(paused())));
    assert_eq!(send(&state), Ok(to_side.clone()));
    let main = Location::read(&chat_path(waiting()));
    run(&mut state, [Command::Open(main), write("to all")]);
    assert_eq!(send(&state), Ok(say(here(waiting()), "to all")));
    // A press that was made of the side before.
    run(&mut state, [to_side]);
    assert_eq!(state.draft(), "to all");
    let on_its_way = state.sent_to(here(waiting())).unwrap();
    assert_eq!(on_its_way.agent(), Some(paused()));
    run(&mut state, [Command::Open(side(waiting(), paused()))]);
    assert_eq!(state.draft(), "", "its words went along");
}

#[test]
fn a_message_to_a_sub_agent_that_ends_before_it_is_sent_stays_where_it_was_written() {
    let world = World::new();
    let (mut state, post) = working(&world);
    run(&mut state, [write("wait")]);
    let pressed = Command::Say(here(quiet()), message("wait").to(Some(agent())));
    assert_eq!(state.check(&pressed), Ok(()));
    hear(&mut state, &post, [finished()]);
    assert_eq!(state.run(pressed), Err(Refusal::Ended));
    assert_eq!(state.check_typing(Field::Message), Err(Refusal::Ended));
    assert_eq!(state.draft(), "wait");
    assert_eq!(posts(&state).len(), 1, "the one before");
    assert_eq!(state.sent_to(here(quiet())), None);
    let why = "This sub-agent has ended, so it takes no more messages: switch to the main agent to \
               send one.";
    assert_eq!(state.takes_none().unwrap().to_string(), why);
    run(
        &mut state,
        [Command::Open(Location::read(&chat_path(quiet())))],
    );
    assert_eq!((state.draft(), state.takes_none()), ("", None));
    assert_eq!(state.check_typing(Field::Message), Ok(()));
}

/// The service looks at whether it has ended as the message is taken, and gives it to the main agent then.
#[test]
fn a_message_that_the_main_agent_took_instead_is_told_and_led_to() {
    let world = World::new();
    let (mut state, post) = working(&world);
    let passed_on = Heard::Update(Update::Redirected {
        agent: agent(),
        status: parse("\"finished\""),
    });
    hear(&mut state, &post, [passed_on, took(62, "wait")]);
    let what = "Sub-agent \u{201c}Survey\u{201d} had ended, so the main agent took the message to it, in \
                \u{201c}Who was there?\u{201d}.";
    assert_eq!(state.told(), [what]);
    let key = NoticeKey::PassedOn(quiet(), agent());
    let notice = state.notices().get(&key).unwrap().clone();
    assert_eq!(notice.text, what);
    assert!(!said(&state, quiet(), Some(agent())).contains("wait"));
    run(&mut state, [Command::Open(notice.to)]);
    assert!(said(&state, quiet(), None).ends_with("go|wait"));
    assert_eq!(state.notices().get(&key), None);
}

/// Each says it of its own sub-agent, and stays only where a turn has the message: one that was cut off waits again.
#[test]
fn a_message_that_was_passed_on_and_is_back_in_the_queue_has_no_notice() {
    let other: SubagentId = numbered(70).parse().unwrap();
    let passed_on = |agent| {
        Heard::Update(Update::Redirected {
            agent,
            status: parse("\"finished\""),
        })
    };
    let world = World::new();
    world.keeps(quiet(), |held| {
        let target = context(SHARE).to_string();
        let own = child(&other.to_string(), "call-70", &target, "finished");
        held.children.push(own);
    });
    let (mut state, post) = working(&world);
    let has = |state: &State, agent| {
        let key = NoticeKey::PassedOn(quiet(), agent);
        state.notices().get(&key).is_some()
    };
    let first = [passed_on(agent()), took(62, "one"), committed()];
    hear(&mut state, &post, first);
    hear(&mut state, &post, [passed_on(other), took(63, "two")]);
    assert_eq!([agent(), other].map(|it| has(&state, it)), [true, true]);
    let mut done = state.clone();
    hear(&mut done, &post, [committed(), ended(Ending::Done)]);
    assert_eq!([agent(), other].map(|it| has(&done, it)), [true, true]);
    let main = Location::read(&chat_path(quiet()));
    run(&mut done, [Command::Open(main)]);
    assert_eq!([agent(), other].map(|it| has(&done, it)), [false, false]);

    hear(&mut state, &post, [ended(Ending::Cut(None))]);
    assert_eq!([agent(), other].map(|it| has(&state, it)), [true, false]);
}

#[test]
fn how_a_sub_agent_stands_shows_as_it_changes_and_is_told_once() {
    let world = World::new();
    let (mut state, post) = working(&world);
    let call = parse(&pending(&numbered(33), "call-1/c1", "list", "{}"));
    let paused = Heard::Update(Update::Paused {
        agent: agent(),
        calls: vec![Ok(call)],
    });
    let started = || {
        Heard::Update(Update::Started {
            agent: agent(),
            call: parse("\"call-1\""),
            target: context(TOUR),
            name: Some("Survey".to_owned()),
        })
    };
    let failed = Heard::Update(Update::Finished {
        agent: agent(),
        status: parse("\"failed\""),
        item: None,
    });
    let stands = |state: &State| {
        let name = agents(state).0.remove(1);
        // How it stands comes before the context that it works over.
        let own = name.strip_prefix("Sub-agent \u{201c}Survey\u{201d} \u{b7} ");
        let own = own.and_then(|it| it.strip_suffix(" \u{b7} tour"));
        own.unwrap_or(&name).to_owned()
    };
    for (heard, now) in [
        (text(Some(agent()), "so"), "running"),
        (paused, "decision waiting"),
        (started(), "running"),
        (finished(), "finished"),
        (started(), "running"),
        (failed, "failed"),
    ] {
        let before = stands(&state);
        hear(&mut state, &post, [heard]);
        assert_eq!(stands(&state), now);
        let told = (before != now).then(|| format!("Sub-agent \u{201c}Survey\u{201d}: {now}."));
        assert_eq!(state.told(), Vec::from_iter(told));
    }
    world.chats.borrow_mut().stands(agent(), "failed");
    hear(&mut state, &post, [ended(Ending::Done)]);
    world.settle(&mut state);
    world.run(&mut state, Command::Reload);
    assert_eq!(state.told(), [""; 0], "a read says the same");
}

/// The read may come after an answer has started, and the sub-agent worked on in that.
#[test]
fn what_was_read_of_a_sub_agent_before_an_answer_started_says_nothing_of_it_after() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    world.chats.borrow_mut().stands(agent(), "running");
    world.run(&mut state, Command::Reload);
    run(&mut state, [Command::Open(side(quiet(), agent()))]);
    state.settle_with(|it| match it {
        Request::Subagent(..) => None,
        _ => world.answer(it),
    });
    let is_side = |it: &Wait| matches!(it.request, Request::Subagent(..));
    let wait = state.waits_for().into_iter().find(is_side).unwrap();
    let late = world.answer(&wait.request).unwrap();
    run(&mut state, [say(here(quiet()), "go")]);
    let post = posts(&state).remove(0);
    hear(&mut state, &post, [Heard::Started, finished()]);
    state.answer(&wait, late);
    assert_eq!(state.check_typing(Field::Message), Err(Refusal::Ended));
}

/// The service says that it runs until the next answer.
#[test]
fn a_sub_agent_has_stopped_once_the_person_stops_the_answer_that_ran_it() {
    let world = World::new();
    let (mut state, _) = working(&world);
    run(&mut state, [Command::Stop(quiet())]);
    world.settle(&mut state);
    let (names, _) = agents(&state);
    assert_eq!(
        names[1],
        "Sub-agent \u{201c}Survey\u{201d} \u{b7} stopped \u{b7} tour"
    );
    assert_eq!(state.check_typing(Field::Message), Err(Refusal::Ended));
}

/// A model gives the names.
#[test]
fn each_agent_is_told_from_the_others_whatever_a_model_calls_it() {
    let world = World::new();
    let named = |number: u32, name: &str| {
        let own = child(
            &numbered(number),
            &format!("call-{number}"),
            &context(SHARE).to_string(),
            "running",
        );
        own.replace(r#""name":"Survey""#, &format!(r#""name":{name}"#))
    };
    let long = format!("\"{}\"", "a very long name ".repeat(20));
    world.keeps(quiet(), |held| {
        held.children = vec![
            named(70, r#""Main agent""#),
            named(71, r#""Survey""#),
            named(72, r#""Survey""#),
            named(73, r#""Survey (2)""#),
            named(69, r#""Survey\u201d (2) \u00b7 share \u00b7 finished""#),
            named(74, r#""a\u202eb\nc""#),
            named(75, r#"" ""#),
            named(76, "null"),
            named(77, &long),
        ];
    });
    let mut state = world.open(&chat_path(quiet()));
    let (names, chosen) = agents(&state);
    let begins: String = "a very long name ".repeat(20).chars().take(60).collect();
    let expected = [
        "\u{201c}Main agent\u{201d}",
        "\u{201c}Survey\u{201d}",
        "\u{201c}Survey\u{201d} (2)",
        "\u{201c}Survey (2)\u{201d}",
        "\u{201c}Survey\u{2019} (2) \u{b7} share \u{b7} finished\u{201d}",
        "\u{201c}a\u{FFFD}b\u{FFFD}c\u{201d}",
        "without a name",
        "without a name (2)",
        &format!("\u{201c}{begins}\u{2026}\u{201d}"),
    ];
    let expected = expected.map(|it| format!("Sub-agent {it} \u{b7} running \u{b7} share"));
    assert_eq!(names[0], "Main agent");
    assert_eq!(names[1..], expected);
    assert_eq!(chosen, Some(0));

    // Later ones, and one that can't be read, change no name that was given, and can't take its place.
    let cant = numbered(80);
    world.keeps(quiet(), |held| {
        held.children.extend([
            named(78, r#""Survey""#),
            named(79, r#""that can't be read""#),
            named(81, r#""The main agent""#),
            named(82, r#""Main agent.""#),
            named(83, r#""M\u0430in agent""#),
            format!(r#"{{"id":"{cant}","name":7}}"#),
        ]);
    });
    world.run(&mut state, Command::Reload);
    let (later, _) = agents(&state);
    assert_eq!(later[..names.len()], names);
    let rest = [
        "Sub-agent \u{201c}Survey\u{201d} (3) \u{b7} running \u{b7} share",
        "Sub-agent \u{201c}that can't be read\u{201d} \u{b7} running \u{b7} share",
        "Sub-agent \u{201c}The main agent\u{201d} \u{b7} running \u{b7} share",
        "Sub-agent \u{201c}Main agent.\u{201d} \u{b7} running \u{b7} share",
        "Sub-agent \u{201c}M\u{430}in agent\u{201d} \u{b7} running \u{b7} share",
        "Sub-agent that can't be read",
    ];
    assert_eq!(later[names.len()..], rest);
    // The closed choice leaves out our word, and keeps the marks around whatever a model said. What is ours has none.
    let Some(Kind::Select { options, .. }) =
        state.control(&Focus::View(InView::Agent)).map(|it| it.kind)
    else {
        panic!("a select")
    };
    let alone: Vec<String> = options.iter().map(|it| it.shown().to_string()).collect();
    let long = format!("\u{201c}{begins}\u{2026}\u{201d}");
    let expected = [
        "Main agent",
        "\u{201c}Main agent\u{201d}",
        "\u{201c}Survey\u{201d}",
        "\u{201c}Survey\u{201d} (2)",
        "\u{201c}Survey (2)\u{201d}",
        "\u{201c}Survey\u{2019} (2) \u{b7} share \u{b7} finished\u{201d}",
        "\u{201c}a\u{FFFD}b\u{FFFD}c\u{201d}",
        "Without a name",
        "Without a name (2)",
        &long,
        "\u{201c}Survey\u{201d} (3)",
        "\u{201c}that can't be read\u{201d}",
        "\u{201c}The main agent\u{201d}",
        "\u{201c}Main agent.\u{201d}",
        "\u{201c}M\u{430}in agent\u{201d}",
        "Can't be read",
    ];
    assert_eq!(alone, expected);
}

#[test]
fn a_place_that_names_a_sub_agent_which_is_not_there_says_so_and_leads_to_the_main_one() {
    let world = World::new();
    let nobody: SubagentId = numbered(999).parse().unwrap();
    let mut state = world.open(&side(quiet(), nobody).to_string());
    assert_eq!(state.takes_none(), Some(Refusal::NoAgent));
    assert_eq!(state.check_typing(Field::Message), Err(Refusal::NoAgent));
    let (names, chosen) = agents(&state);
    assert_eq!((names.len(), chosen), (2, None));
    let Kind::Select { mut options, .. } = state.control(&Focus::View(InView::Agent)).unwrap().kind
    else {
        panic!("a select")
    };
    let to_main = options.remove(0).sends.unwrap();
    // One that can't be read is another matter, and shows among them.
    world.keeps(quiet(), |held| {
        let id = nobody.to_string();
        held.children.push(format!(r#"{{"id":"{id}","name":7}}"#));
    });
    world.run(&mut state, Command::Reload);
    assert_eq!(state.takes_none(), Some(Refusal::UnreadAgent));
    let (names, chosen) = agents(&state);
    assert_eq!(names[2], "Sub-agent that can't be read");
    assert_eq!(chosen, Some(2));
    world.run(&mut state, to_main);
    assert_eq!(state.location().to_string(), chat_path(quiet()));
    assert_eq!(agents(&state).1, Some(0));
    assert_eq!(state.takes_none(), None);
}

/// A sub-agent that was there as the person wrote to it, and isn't any more.
#[test]
fn what_was_written_to_a_sub_agent_that_is_gone_stays() {
    let world = World::new();
    let mut state = world.open(&side(waiting(), paused()).to_string());
    run(&mut state, [write("to the side")]);
    world.keeps(waiting(), |held| held.children.clear());
    world.run(&mut state, Command::Reload);
    assert_eq!(state.takes_none(), Some(Refusal::NoAgent));
    assert_eq!(state.draft(), "to the side");
    assert_eq!(send(&state), Err(Refusal::NoAgent));
}

#[test]
fn the_agent_that_shows_is_kept_in_the_place_for_back_and_for_the_next_run() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [Command::Open(side(quiet(), agent()))]);
    let kept = state
        .waits_for()
        .into_iter()
        .find_map(|it| match it.request {
            Request::Place(at) => Some(at),
            _ => None,
        });
    assert_eq!(kept, Some(side(quiet(), agent())));
    run(&mut state, [Command::Back]);
    assert_eq!(state.location().to_string(), chat_path(quiet()));
    run(&mut state, [Command::Forward]);
    assert_eq!(state.location(), side(quiet(), agent()));
    assert_eq!(agents(&state).1, Some(1));
}

/// What it saved lies where it worked.
#[test]
fn the_analysis_that_a_sub_agent_saved_is_led_to_from_its_side_alone() {
    let world = World::new();
    let mut state = world.open(&chat_path(quiet()));
    let analysis = Focus::View(InView::Analysis);
    assert_eq!(state.control(&analysis), None);
    world.run(&mut state, Command::Open(side(quiet(), agent())));
    let link = state.control(&analysis).unwrap();
    let to = Location::Item {
        context: context(TOUR),
        item: item(2),
    };
    assert_eq!(link.kind, Kind::Link(Ok(Command::Open(to))));
}

/// Discarded, they are given up, whatever becomes of their session. Put back while the person writes something else, they
/// lie beside that.
#[test]
fn words_only_written_in_a_session_that_is_back_return_as_the_person_says() {
    let world = World::new();
    let gone = |state: &mut State| {
        state.settle_with(|request| {
            let is_session = matches!(request, Request::Session(..));
            is_session.then(|| request.failed(crate::support::gone()))
        });
    };
    let act = |state: &State, act| {
        let id = state.unsent().next().unwrap().id();
        let control = state.control(&Focus::View(InView::Unsent(id, act)));
        match control.unwrap().kind {
            Kind::Button(offer) => offer,
            other => panic!("{other:?}"),
        }
    };
    let passes = |state: &mut State| {
        state.settle_with(|it| match it {
            Request::Pause(_) => world.answer(it),
            _ => None,
        });
    };
    let mut state = world.open(&chat_path(quiet()));
    run(&mut state, [write("only written"), Command::Reload]);
    gone(&mut state);
    let discard = act(&state, Act::Discard).unwrap();
    run(&mut state, [discard, Command::Reload]);
    world.settle(&mut state);
    assert_eq!(state.draft(), "", "it was given up");
    let back = act(&state, Act::PutBack).unwrap();

    let mut empty = state.clone();
    run(&mut empty, [back.clone()]);
    assert_eq!((empty.draft(), empty.unsent().count()), ("only written", 0));
    assert_eq!(send(&empty), Err(Refusal::JustMoved), "a second press");
    passes(&mut empty);
    assert!(send(&empty).is_ok());

    run(&mut state, [write("something else"), back]);
    assert_eq!(state.draft(), "something else");
    let beside = state.unsent().next().unwrap();
    assert_eq!(beside.text(), "only written");
    let why = beside.trouble().of_message();
    assert_eq!(why, "You wrote this before, and didn't send it.");
    assert_eq!(act(&state, Act::Again), Err(Refusal::CameBack));
    passes(&mut state);
    assert!(act(&state, Act::Again).is_ok());
    // It doesn't go into the draft by itself once that is empty.
    run(&mut state, [write("")]);
    world.run(&mut state, Command::Reload);
    assert_eq!((state.draft(), state.unsent().count()), ("", 1));
}
