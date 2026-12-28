//! What is in an item, how its ingest goes, and saving it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::chat::{happened, hear, the_events};
use crate::support::files::{Place, content, ingest, save, stages, step};
use crate::support::states::{at, of_item, run};
use crate::support::{ANALYSIS, FAILED, PLAIN, PSYOPS, World, detail, item, silence};
use crate::support::{Frame, finished};
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::{Drawn, Page, PageError, Pdf, Room, Sight, Size};
use mikoshi_domain::content::{Asked, MEMORY_LIMIT, Part, Preview, Text};
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::items::{IngestState, Item, ItemDetail};
use mikoshi_domain::stages::{Progress, Standing, Step};
use mikoshi_domain::time::Zone;
use mikoshi_fixture::answers::SHARE as SHARED;
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::store::Store;
use mikoshi_state::command::{Change, Command, NoticeKey, Pick, Refusal};
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Listen, Outcome, Request, Source, Wait};
use mikoshi_state::state::{Live, Saving, Start, State};
use mikoshi_state::view::{ItemView, Remainder, View};

fn shown(state: &State) -> &ItemView {
    let View::Item(view) = state.view() else {
        panic!("{:?}", state.view());
    };
    view
}

#[test]
fn content_is_read_once_for_each_item_and_again_when_asked() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let listen = content(&state).unwrap();
    hear(&mut state, &listen, [Heard::Read(7)]);
    assert_eq!(shown(&state).content().unwrap().read(), 7);
    let made = mikoshi_domain::events::Happening::ItemDeleted(item(PLAIN));
    let events = the_events(&state);
    hear(&mut state, &events, [happened(made)]);
    world.settle(&mut state);
    assert_eq!(
        content(&state),
        Some(listen.clone()),
        "the item was read again"
    );
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    assert_eq!(content(&state), None);
    let fetch = state.control(&Focus::View(InView::Fetch)).unwrap();
    assert_eq!(fetch.kind.click(), Some(&Ok(Command::Fetch)));
    run(&mut state, [Command::Fetch]);
    let again = content(&state).unwrap();
    assert_ne!(again, listen);
    hear(&mut state, &again, [Heard::Preview(Preview::Empty)]);
    assert_eq!(state.check(&Command::Fetch), Err(Refusal::NotThere));
    world.run(&mut state, Command::Open(Location::read(&of_item(FAILED))));
    assert_eq!(shown(&state).content().unwrap().shown().shown(), None);
    world.run(&mut state, Command::Back);
    assert!(content(&state).is_some());
}

#[test]
fn what_is_large_is_read_only_when_it_is_asked_for() {
    let mut state = World::new().open(&of_item(PLAIN));
    let asked = |state: &State| match content(state).unwrap().source {
        Source::Content(_, asked) => asked,
        other => panic!("{other:?}"),
    };
    assert_eq!(asked(&state), Asked::ByNobody);
    let listen = content(&state).unwrap();
    let large = Heard::Preview(Preview::Large(Kind::Image));
    hear(&mut state, &listen, [large]);
    run(&mut state, [Command::Fetch]);
    assert_eq!(asked(&state), Asked::ByPerson);
}

/// A text of this many lines, of a weight that only a far longer one has.
fn text(part: Part, weight: usize) -> Preview {
    let text = Text::read(Kind::Text, "a line\n".repeat(9), part, None, || true);
    Preview::Text(Text {
        weight,
        ..text.unwrap()
    })
}

/// The part of a text that shows, and how all of it stands.
fn stands(state: &State) -> (Option<Part>, Option<Remainder>) {
    let content = shown(state).content().unwrap();
    let part = match content.shown().shown() {
        Some(Preview::Text(text)) => Some(text.part),
        _ => None,
    };
    (part, content.rest().cloned())
}

/// Opens an item whose text shows its beginning alone.
fn at_a_beginning(world: &World) -> State {
    let mut state = world.open(&of_item(PLAIN));
    let listen = content(&state).unwrap();
    let beginning = Heard::Preview(text(Part::Beginning, 100));
    hear(&mut state, &listen, [beginning]);
    state
}

#[test]
fn the_beginning_stays_while_all_of_a_text_is_read_and_when_that_stops_or_fails() {
    let mut state = at_a_beginning(&World::new());
    let (part, asks) = (Some(Part::Beginning), Focus::View(InView::Fetch));
    assert_eq!(content(&state), None, "nobody asked for more");
    let name = |state: &State| state.control(&asks).map(|it| it.label);
    let offers = name(&state);
    assert!(offers.as_ref().unwrap().starts_with("Show all of it ("));
    assert_eq!(state.check(&Command::StopFetching), Err(Refusal::NotThere));

    run(&mut state, [Command::Fetch]);
    let first = content(&state).unwrap();
    assert!(matches!(first.source, Source::Content(_, Asked::ByPerson)));
    hear(&mut state, &first, [Heard::Read(9)]);
    assert_eq!(stands(&state), (part, Some(Remainder::Reading)));
    assert_eq!(shown(&state).content().unwrap().read(), 9);
    assert_eq!(name(&state).as_deref(), Some("Stop reading"));
    assert_eq!(state.check(&Command::Fetch), Err(Refusal::NotThere));

    run(&mut state, [Command::StopFetching]);
    assert_eq!(content(&state), None, "nothing listens, which ends it");
    assert_eq!(stands(&state), (part, Some(Remainder::Unasked)));
    assert_eq!(name(&state), offers);
    hear(&mut state, &first, [Heard::Preview(text(Part::Whole, 100))]);
    assert_eq!(stands(&state).0, part, "it was stopped");

    for lost in [Heard::Failed(silence()), Heard::Lost] {
        run(&mut state, [Command::Fetch]);
        let again = content(&state).unwrap();
        assert_ne!(again, first);
        hear(&mut state, &again, [lost]);
        assert!(matches!(
            stands(&state),
            (Some(Part::Beginning), Some(Remainder::Failed(_)))
        ));
        assert_eq!((content(&state), name(&state)), (None, offers.clone()));
    }

    run(&mut state, [Command::Fetch]);
    let again = content(&state).unwrap();
    hear(&mut state, &again, [Heard::Preview(text(Part::Whole, 100))]);
    assert_eq!(stands(&state), (Some(Part::Whole), None));
    assert_eq!((content(&state), name(&state)), (None, None));
}

/// An item whose content is another than it was, by its digest, reads that anew: what is still on the way of the old one,
/// and the wish for all of it, go with it.
#[test]
fn an_item_that_holds_another_content_drops_what_is_read_of_the_old() {
    let mut state = at_a_beginning(&World::new());
    run(&mut state, [Command::Fetch]);
    let old = content(&state).unwrap();
    hear(&mut state, &old, [Heard::Read(9)]);
    let reload = |state: &mut State, digest: char| {
        let mut held = detail(item(PLAIN));
        let is_other = digest != ' ';
        if is_other {
            held.item.sha256 = digest.to_string().repeat(64).parse().unwrap();
        }
        run(state, [Command::Reload]);
        state.settle_with(|request| match request {
            Request::Item(_) => Some(Answer::Item(Box::new(Ok(held.clone())))),
            _ => None,
        });
    };
    reload(&mut state, ' ');
    assert_eq!(content(&state), Some(old.clone()), "it is the same still");
    assert_eq!(shown(&state).content().unwrap().read(), 9);

    reload(&mut state, 'b');
    let new = content(&state).unwrap();
    assert_ne!(new, old);
    assert!(matches!(new.source, Source::Content(_, Asked::ByNobody)));
    assert_eq!(shown(&state).content().unwrap().read(), 0);
    hear(&mut state, &old, [Heard::Preview(text(Part::Whole, 100))]);
    assert_eq!(stands(&state).0, None, "it is the old one's");
    hear(
        &mut state,
        &new,
        [Heard::Preview(text(Part::Beginning, 100))],
    );
    assert_eq!(
        stands(&state),
        (Some(Part::Beginning), Some(Remainder::Unasked))
    );
}

#[test]
fn a_text_that_was_left_is_there_again_without_being_read() {
    let world = World::new();
    let mut state = at_a_beginning(&world);
    run(&mut state, [Command::Fetch]);
    let first = state.step();
    // Left while it is read: the beginning is there, and nothing goes on.
    let other = || Command::Open(Location::read(&of_item(FAILED)));
    world.run(&mut state, other());
    world.run(&mut state, Command::Back);
    let beginning = (Some(Part::Beginning), Some(Remainder::Unasked));
    assert_eq!((stands(&state), content(&state)), (beginning, None));

    run(&mut state, [Command::Fetch]);
    let listen = content(&state).unwrap();
    hear(
        &mut state,
        &listen,
        [Heard::Preview(text(Part::Whole, 100))],
    );
    world.run(&mut state, other());
    assert!(state.steps().any(|step| step == first));
    world.run(&mut state, Command::Back);
    assert_eq!(state.step(), first);
    assert_eq!(
        (stands(&state).0, content(&state)),
        (Some(Part::Whole), None)
    );
}

/// However many a person goes to, those that are kept take no more than one may.
#[test]
fn a_heavy_text_that_was_left_is_let_go_of_for_another_and_says_so() {
    let world = World::new();
    let mut state = at_a_beginning(&world);
    run(&mut state, [Command::Fetch]);
    let listen = content(&state).unwrap();
    let heavy = || Heard::Preview(text(Part::Whole, MEMORY_LIMIT / 2 + 1));
    hear(&mut state, &listen, [heavy()]);
    let first = state.step();
    world.run(&mut state, Command::Open(Location::read(&of_item(FAILED))));
    assert!(state.steps().any(|step| step == first), "it is kept");
    let listen = content(&state).unwrap();
    hear(&mut state, &listen, [heavy()]);
    assert!(state.steps().all(|step| step != first), "it is let go of");

    world.run(&mut state, Command::Back);
    let listen = content(&state).unwrap();
    assert!(
        matches!(listen.source, Source::Content(_, Asked::ByNobody)),
        "only its beginning is read"
    );
    let beginning = Heard::Preview(text(Part::Beginning, 100));
    hear(&mut state, &listen, [beginning]);
    let stood = (Some(Part::Beginning), Some(Remainder::LetGo));
    assert_eq!((stands(&state), content(&state)), (stood, None));
    // The other is kept meanwhile, and is what there is ahead.
    world.run(&mut state, Command::Forward);
    assert_eq!(
        (stands(&state).0, content(&state)),
        (Some(Part::Whole), None)
    );
}

#[test]
fn what_is_not_shown_yet_cannot_be_asked_for_and_can_be_saved() {
    let mut state = World::new().open(&of_item(PLAIN));
    let listen = content(&state).unwrap();
    let not_yet = Heard::Preview(Preview::NotYet(Kind::Video));
    hear(&mut state, &listen, [not_yet]);
    assert_eq!(state.check(&Command::Fetch), Err(Refusal::NotThere));
    assert_eq!(state.control(&Focus::View(InView::Fetch)), None);
    let save = state.control(&Focus::View(InView::Save)).unwrap();
    assert!(save.kind.click().unwrap().is_ok(), "{save:?}");
}

/// Its events tell that it runs, which the read didn't, and then that it is over or begins again. What it is then the next
/// read says, and until that has come it doesn't wait again.
#[test]
fn an_ingest_that_ran_never_waits_again_before_it_is_read() {
    let end = || {
        step(Step::Ended {
            outcome: IngestState::Completed,
            reason: None,
        })
    };
    let missed = || Heard::Stage(Told::Connected { missed: true });
    let cases = [
        ("it ends", vec![end()], IngestState::Completed),
        (
            "it ends and is retried",
            vec![end(), step(Step::Retried)],
            IngestState::Pending,
        ),
        (
            "it is retried",
            vec![step(Step::Retried)],
            IngestState::Pending,
        ),
        (
            "all comes again",
            vec![missed(), end()],
            IngestState::Failed,
        ),
    ];
    for (what, told, then) in cases {
        let world = World::new();
        let mut state = world.open(&of_item(FAILED));
        world.run(
            &mut state,
            Command::Change(Change::RetryIngest(item(FAILED))),
        );
        let listen = stages(&state).unwrap();
        let started = Step::Started {
            attempt: Some(1),
            replica: None,
        };
        let runs = [Step::Queued, started].map(|step| {
            Heard::Stage(Told::Event(Ok(Progress {
                time: None,
                job: Some("job-1".to_owned()),
                step,
            })))
        });
        for (heard, says) in runs
            .into_iter()
            .zip([IngestState::Pending, IngestState::Running])
        {
            hear(&mut state, &listen, [heard]);
            assert_eq!(shown(&state).ingest(), Some(says), "{what}");
        }
        for heard in told {
            hear(&mut state, &listen, [heard]);
            let says = shown(&state).ingest();
            assert_eq!(says, Some(IngestState::Running), "{what}");
        }
        state.settle_with(|it| {
            let mut answer = world.answer(it);
            if let Some(Answer::Item(read)) = &mut answer {
                read.as_mut().as_mut().unwrap().item.ingest = then.clone();
            }
            answer
        });
        assert_eq!(shown(&state).ingest(), Some(then), "{what}");
    }
}

/// Where the client hears nothing else, an ingest would stand as running for good beside stages that show its end. The
/// events of the runs before are told as the item opens too, and cost one read, not one for each.
#[test]
fn an_end_that_only_the_item_s_own_events_tell_has_it_read_again_once() {
    let reads = |state: &State| {
        let waits = state.waits_for().into_iter().map(|it| it.request);
        waits.filter(|it| matches!(it, Request::Item(_))).count()
    };
    let over = |outcome| {
        step(Step::Ended {
            outcome,
            reason: None,
        })
    };
    let failed = || over(IngestState::Failed);
    let again = [failed(), step(Step::Retried), failed(), step(Step::Retried)];
    let goes_on = || step(Step::Retried);
    let cases = [
        ("one end", vec![failed()], IngestState::Failed, 1),
        (
            "old runs",
            [&again[..], &[failed()]].concat(),
            IngestState::Failed,
            1,
        ),
        (
            "it goes on",
            vec![failed(), goes_on()],
            IngestState::Pending,
            1,
        ),
        ("nothing new", vec![goes_on()], IngestState::Pending, 0),
    ];
    for (what, told, now, count) in cases {
        let world = World::new();
        let mut state = world.open(&of_item(FAILED));
        world.run(
            &mut state,
            Command::Change(Change::RetryIngest(item(FAILED))),
        );
        let events = the_events(&state);
        hear(&mut state, &events, [Heard::Lost]);
        let listen = stages(&state).unwrap();
        let mut before = 0;
        let mut asked = 0;
        for heard in told {
            hear(&mut state, &listen, [heard]);
            let under_way = reads(&state);
            asked += usize::from(under_way > before);
            before = under_way;
        }
        let mut answered = 0;
        state.settle_with(|it| {
            let mut answer = world.answer(it);
            if let Some(Answer::Item(read)) = &mut answer {
                answered += 1;
                read.as_mut().as_mut().unwrap().item.ingest = now.clone();
            }
            answer
        });
        assert_eq!(shown(&state).ingest(), Some(now), "{what}");
        assert_eq!((asked, answered), (count, count), "{what}");
    }
}

/// The pauses that end the telling of what happened before, by their turns.
fn pauses(state: &State) -> Vec<Wait> {
    let waits = state.waits_for().into_iter();
    waits
        .filter(|it| matches!(it.request, Request::Pause(_)))
        .collect()
}

#[test]
fn the_stages_open_while_the_ingest_goes_on_or_can_be_retried_and_a_person_says_otherwise() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    assert!(shown(&state).shows_stages(), "it can be retried");
    assert_eq!(shown(&state).steps(), None, "no event tells of it");
    let listen = stages(&state).unwrap();
    for heard in ingest() {
        hear(&mut state, &listen, [heard]);
        // They tell of what is long over.
        let stands = shown(&state).ingest();
        assert_eq!(stands, Some(IngestState::Failed));
    }
    let told = shown(&state).steps().unwrap();
    assert_eq!(told[4].standing, Standing::Failed);
    assert_eq!(told[4].reason.as_deref(), Some("no model"));

    // Closing them was for the run before.
    run(&mut state, [Command::ShowStages(false)]);
    assert!(!shown(&state).shows_stages());
    let retry = Command::Change(Change::RetryIngest(item(FAILED)));
    world.run(&mut state, retry.clone());
    let named = shown(&state).detail().shown().unwrap().item.name.clone();
    let pending = format!("The ingest of {named} is pending.");
    assert_eq!(state.told(), [pending.as_str()]);
    assert!(shown(&state).shows_stages());
    // That run is over, though no event says yet that another began.
    let told = shown(&state).steps().unwrap();
    assert!(
        told[1..]
            .iter()
            .all(|it| it.standing == Standing::Pending && it.reason.is_none()),
        "{told:?}"
    );
    hear(
        &mut state,
        &listen,
        [step(Step::Retried), step(Step::Queued)],
    );
    assert_eq!(state.check(&retry), Err(Refusal::NotRetryable));
    run(&mut state, [Command::ShowStages(false)]);
    assert!(!shown(&state).shows_stages());
    let outcome = IngestState::Completed;
    let over = Step::Ended {
        outcome,
        reason: None,
    };
    run(&mut state, [Command::ShowStages(true)]);
    hear(&mut state, &listen, [step(over)]);
    assert!(shown(&state).shows_stages(), "the person opened them");

    let missed = Heard::Stage(Told::Connected { missed: true });
    hear(&mut state, &listen, [missed]);
    let told = shown(&state).stages().unwrap().stages().clone();
    assert!(!told.is_over(), "what was told before comes again");
    hear(&mut state, &listen, [Heard::Lost]);
    assert_eq!(shown(&state).stages().unwrap().live(), &Live::Ended);
    assert_eq!(stages(&state), None);
    world.run(&mut state, Command::Reload);
    assert!(stages(&state).is_some());
}

/// The answer to the retry and the events of the new run come by two connections, in either order.
#[test]
fn a_retry_that_is_answered_late_keeps_what_its_run_did_meanwhile() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    let listen = stages(&state).unwrap();
    hear(&mut state, &listen, ingest());
    let quiet = pauses(&state).remove(0);
    state.answer(&quiet, Answer::Paused);
    let retry = Command::Change(Change::RetryIngest(item(FAILED)));
    run(&mut state, [retry]);
    let job = |step| {
        Heard::Stage(Told::Event(Ok(Progress {
            time: None,
            job: Some("job-1".to_owned()),
            step,
        })))
    };
    let started = Step::Started {
        attempt: Some(1),
        replica: None,
    };
    let goes = [step(Step::Retried), job(Step::Queued), job(started)];
    hear(&mut state, &listen, goes);
    let before = shown(&state).steps();
    let retried = state.waits_for().into_iter();
    let mut retried = retried.filter(|it| matches!(it.request, Request::Change(..)));
    let wait = retried.next().unwrap();
    state.answer(
        &wait,
        Answer::Change(Ok(Outcome::Retried(IngestState::Pending))),
    );
    assert_eq!(shown(&state).ingest(), Some(IngestState::Running));
    assert_eq!(shown(&state).steps(), before);
}

/// Nothing marks where the history ends, so it is told once nothing more has come for a moment, or at the latest some time
/// after the connection.
#[test]
fn the_history_counts_as_told_after_a_pause_that_each_event_begins_anew() {
    let world = World::new();
    let knows = |state: &State| shown(state).stages().unwrap().knows_history();
    let end = |state: &mut State, wait: &Wait| state.answer(wait, Answer::Paused);
    let begin = || {
        let mut state = world.open(&of_item(FAILED));
        assert_eq!((knows(&state), pauses(&state)), (false, Vec::new()));
        let listen = stages(&state).unwrap();
        hear(&mut state, &listen, ingest());
        (state, listen)
    };
    let (mut state, listen) = begin();
    let first = pauses(&state);
    assert_eq!(first.len(), 2);
    hear(&mut state, &listen, [step(Step::Retried)]);
    let second = pauses(&state);
    end(&mut state, &first[0]);
    assert!(!knows(&state), "more came since");
    end(&mut state, &second[0]);
    assert!(knows(&state));
    assert!(pauses(&state).is_empty());

    // One that never pauses.
    let (mut state, listen) = begin();
    let last = pauses(&state).pop().unwrap();
    for batch in 1..9 {
        hear(&mut state, &listen, [step(Step::Committed(batch))]);
    }
    end(&mut state, &last);
    assert!(knows(&state));

    // While the connection is lost, silence says nothing. After the next what was told so far isn't told again.
    for lost in [Told::Lost(silence()), Told::Reconnecting] {
        let (mut state, listen) = begin();
        let lost = || Heard::Stage(lost.clone());
        let again = |missed| Heard::Stage(Told::Connected { missed });
        hear(&mut state, &listen, [lost()]);
        assert!(pauses(&state).is_empty());
        hear(&mut state, &listen, [again(false)]);
        let quiet = pauses(&state).remove(0);
        end(&mut state, &quiet);
        assert!(knows(&state));
        hear(&mut state, &listen, [lost(), again(false)]);
        assert!(knows(&state), "what comes now is news");
        hear(&mut state, &listen, [lost(), again(true)]);
        assert!(!knows(&state), "all of it comes again");
    }
}

/// Else it comes under the pointer a moment later, and pushes down what stood there.
#[test]
fn the_button_for_the_stages_is_there_as_a_person_comes_back_before_anything_is_read() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let before = stages(&state).unwrap();
    world.run(&mut state, Command::Open(Location::read(&of_item(FAILED))));
    run(&mut state, [Command::Back]);
    assert!(shown(&state).detail().is_reading());
    assert!(state.control(&Focus::View(InView::Stages)).is_some());
    assert_ne!(stages(&state), Some(before), "it is told all of it again");
}

#[test]
fn only_a_file_has_stages() {
    let state = World::new().open(&of_item(ANALYSIS));
    assert_eq!(stages(&state), None);
    assert_eq!(state.control(&Focus::View(InView::Stages)), None);
    assert!(content(&state).is_some());
}

#[test]
fn a_save_goes_on_elsewhere_and_its_failure_leads_back() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let held = Box::new(detail(item(PLAIN)).item);
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    let pick = Command::Pick(Pick::Place(held.clone()));
    assert_eq!(button.kind.click(), Some(&Ok(pick)));
    // The person opened a dialog while the system's own was open.
    run(&mut state, [Command::ShowHelp]);
    let to_disk = Command::Save(held, PathBuf::from("a"));
    run(&mut state, [to_disk.clone(), Command::Close]);
    assert_eq!(state.check(&to_disk), Err(Refusal::Saving));
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    let stop = Command::StopSaving(item(PLAIN));
    assert_eq!(button.kind.click(), Some(&Ok(stop.clone())));
    world.run(&mut state, Command::Open(Location::read(&at(PSYOPS))));
    let listen = save(&state).unwrap();
    hear(&mut state, &listen, [Heard::Read(5)]);
    assert_eq!(state.saves()[0].written(), 5);
    hear(&mut state, &listen, [Heard::Failed(silence())]);
    let notice = state.notices().get(&NoticeKey::Save(item(PLAIN))).unwrap();
    assert_eq!(notice.to, Location::read(&of_item(PLAIN)));
    run(&mut state, [to_disk.clone()]);
    assert!(state.notices().is_empty());
    run(&mut state, [stop]);
    assert_eq!(save(&state), None);
    let stopped = Saving::Done("Stopped saving item 3.".to_owned());
    assert_eq!(state.saving_of(item(PLAIN)), Some(stopped));
    assert!(state.notices().is_empty(), "the person knows");
}

/// What is said of a download that failed is one thing, in the notices and where it was asked for: dismissing the notice
/// leaves it said there, and what is forgotten is forgotten in both.
#[test]
fn a_failed_download_says_the_same_in_its_notice_and_in_its_place() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let own = shown(&state).detail().shown().unwrap().item.clone();
    // The same by a number of its own.
    let like = |number: usize| Item {
        id: format!("01a28f30-0000-7000-8000-{number:012}")
            .parse()
            .unwrap(),
        ..own.clone()
    };
    let fails = |state: &mut State, item: &Item| {
        run(state, [Command::Save(Box::new(item.clone()), "a".into())]);
        let listen = save(state).unwrap();
        hear(state, &listen, [Heard::Failed(silence())]);
    };
    let first = like(1);
    fails(&mut state, &first);
    let key = NoticeKey::Save(first.id);
    let said = state.notices().get(&key).unwrap().text.clone();
    assert_eq!(
        state.saving_of(first.id),
        Some(Saving::Failed(said.clone()))
    );
    run(&mut state, [Command::Dismiss(key.clone())]);
    assert_eq!(state.notices().get(&key), None);
    assert_eq!(state.saving_of(first.id), Some(Saving::Failed(said)));
    assert_eq!(
        state.run(Command::Dismiss(key.clone())),
        Err(Refusal::NotThere)
    );
    // Another fails, and then it does again, which is news again.
    fails(&mut state, &like(2));
    fails(&mut state, &first);
    assert!(state.notices().get(&key).is_some());
    run(&mut state, [Command::Dismiss(key)]);

    // Fifty are remembered: the one that was seen goes first, though one is older, and then the oldest with its notice.
    for number in 3..=51 {
        fails(&mut state, &like(number));
    }
    assert_eq!(state.saving_of(first.id), None);
    assert_eq!(state.notices().len(), 50);
    fails(&mut state, &like(52));
    let second = like(2).id;
    assert_eq!(state.saving_of(second), None);
    assert_eq!(state.notices().get(&NoticeKey::Save(second)), None);
    assert_eq!(state.notices().len(), 50);

    // One that ends well has no notice, and is said all the same: it takes the place of the oldest.
    let last = like(53);
    run(
        &mut state,
        [Command::Save(Box::new(last.clone()), "a".into())],
    );
    let listen = save(&state).unwrap();
    hear(&mut state, &listen, [Heard::Saved("/x/a.txt".into())]);
    let saved = Saving::Done("Saved a.txt in x.".to_owned());
    assert_eq!(state.saving_of(last.id), Some(saved));
    assert_eq!(state.saving_of(like(3).id), None);
    assert_eq!(state.notices().len(), 49);
}

#[test]
fn a_download_goes_to_the_person_s_downloads_by_a_name_made_safe() {
    let world = World::new();
    let start = Start {
        location: Location::read(&of_item(PLAIN)),
        downloads: Some(PathBuf::from("/downloads")),
        ..Start::in_zone(Zone::UTC)
    };
    let mut state = State::new(start);
    world.settle(&mut state);
    let mut held = detail(item(PLAIN)).item;
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    assert_eq!(button.label, format!("Download {}", held.name));
    let to = |name: &str| PathBuf::from("/downloads").join(name);
    let save = Command::Save(Box::new(held.clone()), to(&held.name));
    assert_eq!(button.kind.click(), Some(&Ok(save)));
    held.name = "../../.evil".to_owned();
    let answer = |request: &Request| match request {
        Request::Item(_) => Some(Answer::Item(Box::new(Ok(ItemDetail {
            item: held.clone(),
            ..detail(item(PLAIN))
        })))),
        _ => None,
    };
    run(&mut state, [Command::Reload]);
    state.settle_with(answer);
    let button = state.control(&Focus::View(InView::Save)).unwrap();
    let Some(Ok(Command::Save(_, to))) = button.kind.click() else {
        panic!("{button:?}");
    };
    assert_eq!(*to, PathBuf::from("/downloads/evil"));
}

#[test]
fn an_item_shows_and_is_saved_whole_or_not_at_all() {
    let store = Store::new(4, |it| it);
    let held = store.add("../../evil.txt", "text/plain", b"a ghost", &[SHARED]);
    let place = Place::new("shown", store);
    let mut app = place.open(&format!("/contexts/{SHARED}/items/{}", held.id));
    finished(&mut app, SOON);
    let View::Item(view) = app.state().view() else {
        panic!("{:?}", app.state().view());
    };
    let Some(Preview::Text(text)) = view.content().unwrap().shown().shown() else {
        panic!("{:?}", view.content());
    };
    assert_eq!((text.kind, text.letters()), (Kind::Text, "a ghost"));
    let item = Box::new(view.detail().shown().unwrap().item.clone());
    let to = place.folder.join("chosen.txt");
    let folder = place.folder.file_name().unwrap().display();
    assert_eq!(app.run(Command::Save(item.clone(), to.clone())), Ok(()));
    assert_eq!(
        finished(&mut app, SOON).told,
        [format!("Saved chosen.txt in {folder}.")]
    );
    let saved = Saving::Done(format!("Saved chosen.txt in {folder}."));
    assert_eq!(app.state().saving_of(held.id.parse().unwrap()), Some(saved));
    assert_eq!(fs::read(&to).unwrap(), b"a ghost");
    // As a browser does, it never writes over what is there.
    fs::write(&to, b"mine").unwrap();
    assert_eq!(app.run(Command::Save(item.clone(), to.clone())), Ok(()));
    assert_eq!(
        finished(&mut app, SOON).told,
        [format!("Saved chosen (1).txt in {folder}.")]
    );
    assert_eq!(fs::read(&to).unwrap(), b"mine");
    assert_eq!(
        fs::read(place.folder.join("chosen (1).txt")).unwrap(),
        b"a ghost"
    );

    let nowhere = place.folder.join("no").join("such").join("folder.txt");
    assert_eq!(app.run(Command::Save(item, nowhere)), Ok(()));
    let [told] = &finished(&mut app, SOON).told[..] else {
        panic!("it is told once");
    };
    assert!(told.contains("evil.txt wasn't saved"), "{told}");
    assert!(told.contains("an't make the folder"), "{told}");
    let failed = Saving::Failed(told.clone());
    assert_eq!(
        app.state().saving_of(held.id.parse().unwrap()),
        Some(failed)
    );
}

/// A client that ended in the middle of a save noted what it was writing.
#[test]
fn what_a_crash_left_of_a_save_goes_when_a_client_opens() {
    let store = Store::new(4, |it| it);
    let held = store.add("tape.txt", "text/plain", b"a ghost", &[SHARED]);
    let place = Place::new("left", store);
    let left = place.file(".tape.txt.7-99-1.part", b"a gh");
    let mine = place.file(".mine.part", b"mine");
    let ended = place.folders().state.join("saves").join("1-7");
    fs::create_dir_all(&ended).unwrap();
    let note = serde_json::to_vec(&left).unwrap();
    fs::write(ended.join("0.json"), note).unwrap();
    let mut app = place.open(&format!("/contexts/{SHARED}/items/{}", held.id));
    let since = Instant::now();
    while left.exists() && since.elapsed() < SOON {
        app.finish(Duration::from_millis(10));
    }
    assert!(!left.exists() && mine.exists());

    finished(&mut app, SOON);
    let item = Box::new(shown(app.state()).detail().shown().unwrap().item.clone());
    let away = place
        .folder
        .join("unplugged")
        .join("tapes")
        .join("tape.txt");
    assert_eq!(app.run(Command::Save(item, away)), Ok(()));
    let told = finished(&mut app, SOON).told;
    assert!(told[0].contains("tape.txt wasn't saved"), "{told:?}");
    assert!(
        place.notes().is_empty(),
        "nothing was begun: {:?}",
        place.notes()
    );
}

/// Pages of 600 by 400, of no file that is read.
fn pdf(count: usize) -> Heard {
    let file = fs::File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let sizes = vec![Size::new(400.0, 600.0).unwrap(); count];
    Heard::Preview(Preview::Pdf(Box::new(Pdf::new(file, sizes))))
}

fn page(state: &State) -> Option<(Listen, Page)> {
    let mut listens = state.listens().into_iter();
    listens.find_map(|it| match &it.source {
        Source::Page(page) => Some((it.clone(), page.clone())),
        _ => None,
    })
}

fn sees(seen: std::ops::Range<usize>, wide: u32) -> Sight {
    Sight {
        read: Some(seen.start),
        seen,
        room: Room {
            wide,
            ..Room::default()
        },
    }
}

#[test]
fn the_pages_of_a_pdf_are_asked_for_one_by_one_as_the_window_says_what_shows() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let began = Instant::now();
    let see = |seen, wide, after| Command::SeePages(sees(seen, wide), began + after);
    let first = see(0..1, 100, Duration::ZERO);
    assert_eq!(state.check(&first), Err(Refusal::NotThere));
    let listen = content(&state).unwrap();
    hear(&mut state, &listen, [pdf(9)]);
    assert_eq!(page(&state), None, "nobody has said what shows");
    // The window says it whatever is open over the pages, as when it is made wider beneath a dialog.
    run(&mut state, [Command::ShowHelp, first]);
    let mut asked = Vec::new();
    while let Some((listen, page)) = page(&state) {
        asked.push(page.ask().index());
        let (wide, high) = page.ask().pixels();
        assert_eq!((wide, high), (100, 150));
        let pixels = vec![255; (wide * high * 4) as usize];
        let drawn = Drawn::new((wide, high), pixels.into(), false).unwrap();
        hear(&mut state, &listen, [Heard::Page(page.came(Ok(drawn)))]);
    }
    assert_eq!(asked[0], 0, "the one in view comes first");
    assert!(asked.len() < 9, "{asked:?}");
    assert!(state.pdf().unwrap().drawn(0).is_some());
    // Another width counts once it has stood.
    run(&mut state, [see(0..1, 200, Duration::from_millis(1))]);
    assert_eq!(page(&state), None);
    let at = state.pdf().unwrap().settles().unwrap();
    run(&mut state, [Command::SeePages(sees(0..1, 200), at)]);
    assert_eq!(page(&state).unwrap().1.ask().pixels(), (200, 300));
    // Leaving ends the work, and the pages go with it.
    run(&mut state, [Command::Close]);
    world.run(&mut state, Command::Open(Location::read(&of_item(FAILED))));
    assert_eq!((page(&state), state.pdf()), (None, None));
    world.run(&mut state, Command::Back);
    assert_eq!(state.pdf(), None);
    assert!(content(&state).is_some(), "it is opened again");
}

#[test]
fn a_page_that_failed_is_tried_again_by_itself_once_and_then_where_a_person_asks_if_that_can_help()
{
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    let listen = content(&state).unwrap();
    hear(&mut state, &listen, [pdf(1)]);
    let shows = Command::SeePages(sees(0..1, 100), Instant::now());
    run(&mut state, [shows]);
    let again = Focus::View(InView::TryPage);
    let (first, own) = page(&state).unwrap();
    hear(
        &mut state,
        &first,
        [Heard::Page(own.came(Err(PageError::TooSlow)))],
    );
    let (second, _) = page(&state).unwrap();
    assert_ne!(
        first, second,
        "it is another try, which has to be listened to anew"
    );
    assert_eq!(state.control(&again), None);
    // What comes late of the first is nobody's.
    hear(&mut state, &first, [Heard::Lost]);
    assert_eq!(page(&state).map(|it| it.0), Some(second.clone()));
    // The work that ends by itself is a failure too.
    hear(&mut state, &second, [Heard::Lost]);
    assert_eq!(page(&state), None);
    let button = state.control(&again).unwrap();
    assert_eq!(button.kind.click(), Some(&Ok(Command::TryPage(0))));
    assert_eq!(state.check(&Command::TryPage(1)), Err(Refusal::NotThere));
    run(&mut state, [Command::TryPage(0)]);
    assert_eq!(state.check(&Command::TryPage(0)), Err(Refusal::NotThere));
    let (third, own) = page(&state).unwrap();
    hear(
        &mut state,
        &third,
        [Heard::Page(own.came(Err(PageError::Damaged)))],
    );
    assert_eq!(page(&state), None);
    assert_eq!(state.pdf().unwrap().failed(0), Some(&PageError::Damaged));
    assert_eq!(
        state.control(&again),
        None,
        "it is damaged however often it is tried"
    );
}

/// An event of the job that ingests it.
fn of_job(step: Step) -> Heard {
    Heard::Stage(Told::Event(Ok(Progress {
        time: None,
        job: Some("job-1".to_owned()),
        step,
    })))
}

/// The service keeps what Bunrei tells of a job for longer than its own events, so after a week that is all there is.
#[test]
fn an_ingest_that_is_over_has_no_stage_that_goes_on_where_only_its_job_is_told_of() {
    let world = World::new();
    let mut state = world.open(&of_item(PLAIN));
    assert_eq!(shown(&state).ingest(), Some(IngestState::Completed));
    let listen = stages(&state).unwrap();
    let started = Step::Started {
        attempt: Some(1),
        replica: None,
    };
    let job = [Step::Queued, started, Step::Completed].map(of_job);
    hear(
        &mut state,
        &listen,
        [Heard::Stage(Told::Connected { missed: true })],
    );
    hear(&mut state, &listen, job);
    let stands = shown(&state).steps().unwrap().map(|it| it.standing);
    assert_eq!(stands, [Standing::Complete; 5]);
}

/// Another person has it start again after it was read. That read is older, so nothing says that it is over still. A read of
/// its end that comes before the events do counts, though they tell of the retry last.
#[test]
fn an_ingest_that_another_person_retried_goes_on_whatever_an_older_read_said() {
    for (heard, now) in [
        (vec![], IngestState::Pending),
        (vec![Step::Queued], IngestState::Pending),
        (
            vec![
                Step::Queued,
                Step::Started {
                    attempt: Some(1),
                    replica: None,
                },
            ],
            IngestState::Running,
        ),
    ] {
        let world = World::new();
        let mut state = world.open(&of_item(FAILED));
        let listen = stages(&state).unwrap();
        hear(&mut state, &listen, ingest());
        let quiet = pauses(&state).remove(0);
        state.answer(&quiet, Answer::Paused);
        hear(&mut state, &listen, [step(Step::Retried)]);
        hear(&mut state, &listen, heard.into_iter().map(of_job));
        assert_eq!(shown(&state).ingest(), Some(now.clone()));
        let retry = Command::Change(Change::RetryIngest(item(FAILED)));
        assert_eq!(state.check(&retry), Err(Refusal::NotRetryable));
        let last = shown(&state).steps().unwrap()[4].standing;
        assert_eq!(last, Standing::Pending, "{now:?}");

        state.settle_with(|it| world.answer(it));
        assert_eq!(shown(&state).ingest(), Some(IngestState::Failed));
        let each = shown(&state).steps().unwrap().map(|it| it.standing);
        let goes_on = |it| matches!(it, Standing::Pending | Standing::Active);
        assert!(!each.into_iter().any(goes_on), "{each:?}");
    }
}

/// A read that was asked for before the retry was heard says how it was then. Only one asked for afterwards takes the place
/// of what was heard.
#[test]
fn a_read_that_was_on_its_way_as_a_retry_was_heard_does_not_end_the_ingest_again() {
    let world = World::new();
    let mut state = world.open(&of_item(FAILED));
    let listen = stages(&state).unwrap();
    hear(&mut state, &listen, ingest());
    let quiet = pauses(&state).remove(0);
    state.answer(&quiet, Answer::Paused);
    let reads = |state: &State| {
        let mut waits = state.waits_for().into_iter();
        waits.find(|it| it.request == Request::Item(item(FAILED)))
    };
    run(&mut state, [Command::Reload]);
    let before = reads(&state).unwrap();
    hear(&mut state, &listen, [step(Step::Retried)]);
    assert_eq!(shown(&state).ingest(), Some(IngestState::Pending));

    state.answer(&before, world.answer(&before.request).unwrap());
    assert_eq!(
        shown(&state).ingest(),
        Some(IngestState::Pending),
        "an older read"
    );
    let after = reads(&state).unwrap();
    assert_ne!(after, before);
    state.answer(&after, world.answer(&after.request).unwrap());
    assert_eq!(
        shown(&state).ingest(),
        Some(IngestState::Failed),
        "it failed again since"
    );
    assert_eq!(reads(&state), None);
}
