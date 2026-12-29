//! The stages of a file's ingest as a person meets them: what they say on their tab of the item's details, the line beneath the item's
//! name for as long as not all of it is read, and what is told of that; and an ingest that is started again.

use crate::item::{Numbered, line_at, text, top_of};
use crate::support::{
    self, Announced, Shown, go_to, open_at, press, rest, says, start, state, tab_to,
};
use mikoshi_domain::content::Part;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Event, Happening, Heard as Told};
use mikoshi_domain::items::IngestState;
use mikoshi_domain::stages::{Progress, Step};
use mikoshi_fixture::answers::{DIGEST, SHARE, item};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Change, Command};
use mikoshi_state::details::{Fit, Tab};
use mikoshi_state::focus::{InDetails, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Outcome, Request, Source, Trouble};
use mikoshi_state::settings::TextSize;
use native_contract::Driver;
use native_core::error::Error as ServiceError;
use native_core::problem::Problem;
use native_frame::App as _;
use native_interface::Key;
use native_interface::aria::Role;
use native_surface::Wheel;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const JOB: &str = "01a2a0c0-0000-7000-8000-00000000000a";
const MADE: &str = "2026-12-19T16:00:00Z";
const SIZES: [(f32, f32); 2] = [(1280.0, 720.0), (390.0, 844.0)];
const DETAILS: Id = Id::View(InView::Details);
const LINE: Id = Id::Region(Region::Unwhole);
const READ: &str = "Mikoshi has read all of this file.";
const READING: &str =
    "Mikoshi is still reading this file. A search finds all of it once that is done.";
const RETRY: Id = Id::View(InView::Retry);
const WHY: Id = Id::View(InView::Why);
const TABS: Id = Id::Details(InDetails::Tabs);

/// A service whose file's ingest stands so as it is read, and which answers a retry like this, or not yet.
struct Files {
    ingest: IngestState,
    retry: Option<Result<Outcome, Trouble>>,
    asked: usize,
    /// Whether time goes by, which ends what the state pauses for.
    is_later: bool,
}

impl support::Service for Files {
    fn answer(&mut self, request: &Request) -> Option<Answer> {
        match request {
            Request::Item(_) => {
                let own = item(ITEM, "notes.md").replace("application/pdf", "text/markdown");
                let mut detail: mikoshi_domain::items::ItemDetail =
                    serde_json::from_str(&own).unwrap_or_else(|it| panic!("{it}"));
                detail.item.ingest = self.ingest.clone();
                // As the event of it says, which the service sends as it makes the item.
                detail.item.created = MADE.parse().unwrap_or_else(|it| panic!("{it}"));
                Some(Answer::Item(Box::new(Ok(detail))))
            }
            Request::Change(Change::RetryIngest(_), _) => {
                // It is asked at every look until it answers.
                let answer = self.retry.clone().map(Answer::Change);
                self.asked += usize::from(answer.is_some());
                answer
            }
            Request::Pause(_) => self.is_later.then_some(Answer::Paused),
            _ => None,
        }
    }
}

type Window = Shown<Files>;

fn answering(
    ingest: IngestState,
    size: (f32, f32),
    retry: Option<Result<Outcome, Trouble>>,
) -> Window {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let files = Files {
        ingest,
        retry,
        asked: 0,
        is_later: false,
    };
    open_at(start(place, TextSize::default()), files, size)
}

/// With what happened to it open beside it or over it.
fn at(ingest: IngestState, size: (f32, f32)) -> Window {
    let mut window = answering(ingest, size, None);
    look_into(&mut window);
    window
}

fn look_into(window: &mut Window) {
    for command in [Command::ToggleDetails, Command::ShowTab(Tab::Events)] {
        window.app_mut().app.ask(command);
    }
    rest(window);
    assert!(state(window).shows_details());
}

fn asked(window: &mut Window) -> usize {
    window.app_mut().app.feed_mut().answer.asked
}

fn step(second: u32, step: Step) -> Heard {
    let time = format!("2026-12-19T16:{:02}:{:02}Z", second / 60, second % 60);
    Heard::Stage(Told::Event(Ok(Progress {
        time: time.parse().ok(),
        job: Some(JOB.to_owned()),
        step,
    })))
}

/// Tells it, and leaves the window as it is then.
fn tell(window: &mut Window, it: impl IntoIterator<Item = Heard>) {
    let mut listens = state(window).listens().into_iter();
    let listen = listens.find(|it| matches!(it.source, Source::Stages(_)));
    let listen = listen.unwrap_or_else(|| panic!("nothing listens for its stages"));
    for heard in it {
        window.app_mut().app.feed_mut().state.hear(&listen, heard);
    }
    rest(window);
}

/// Lets the moment go by after which what happened before counts as told.
fn pause(window: &mut Window) {
    window.app_mut().app.feed_mut().answer.is_later = true;
    rest(window);
    window.app_mut().app.feed_mut().answer.is_later = false;
}

/// Has the service hold that the ingest stands so, and tells the client that it changed, which reads the item again.
fn stands(window: &mut Window, ingest: IngestState) {
    let feed = window.app_mut().app.feed_mut();
    feed.answer.ingest = ingest;
    let mut listens = feed.state.listens().into_iter();
    let events = listens.find(|it| it.source == Source::Events);
    let events = events.unwrap_or_else(|| panic!("nothing listens for what happens"));
    let changed = Event {
        id: "one".to_owned(),
        time: None,
        what: Happening::Ingest(DIGEST.parse().unwrap_or_else(|it| panic!("{it:?}"))),
    };
    let changed = Heard::Events(Told::Event(Ok(changed)));
    feed.state.hear(&events, changed);
    rest(window);
}

/// Has it end like this, by its own events and by the read that follows.
fn finish(window: &mut Window, outcome: IngestState, reason: &str) {
    let work = (outcome == IngestState::Completed).then(|| step(31, Step::Completed));
    let end = step(40, ended(outcome.clone(), reason));
    tell(window, work.into_iter().chain([end]));
    stands(window, outcome);
}

fn started(attempt: u32) -> Step {
    Step::Started {
        attempt: Some(attempt),
        replica: Some(format!("replica-{attempt}")),
    }
}

fn ended(outcome: IngestState, reason: &str) -> Step {
    let reason = (!reason.is_empty()).then(|| reason.to_owned());
    Step::Ended { outcome, reason }
}

/// One that runs its first attempt, as was told by the time that the person looks.
fn running(size: (f32, f32)) -> Window {
    let mut window = at(IngestState::Running, size);
    tell(
        &mut window,
        [
            Heard::Stage(Told::Connected { missed: true }),
            step(0, Step::Uploaded),
            step(1, Step::Queued),
            step(2, started(1)),
        ],
    );
    pause(&mut window);
    window
}

/// What is said beneath the item's name, where it is drawn there.
fn line(window: &Window) -> Option<String> {
    let said = support::declared(window, Region::Unwhole)?;
    // A tool is told that the reading is over too, and nothing is drawn of that.
    window.app().extent(&LINE).map(|_| said)
}

/// What is said of each stage, as a tool reads it.
fn stages(window: &Window) -> Vec<String> {
    (0..5)
        .map_while(|at| support::declared(window, Region::Stage(at)))
        .map(|said| said.replace('\n', " | "))
        .collect()
}

#[test]
fn each_stage_says_how_it_stands_and_all_of_it_is_drawn_in_its_order() {
    for size in SIZES {
        let mut window = running(size);
        tell(
            &mut window,
            [
                step(9, Step::Committed(1)),
                step(10, Step::Committed(2)),
                step(62, Step::AttemptFailed(Some("no answer".to_owned()))),
                step(65, started(2)),
            ],
        );
        assert_eq!(
            stages(&window),
            [
                "Uploaded | Complete | Dec 19, 2026, 4:00:00\u{a0}PM",
                "Queued | Complete | Dec 19, 2026, 4:00:01\u{a0}PM",
                "Processing | In progress | since Dec 19, 2026, 4:01:05\u{a0}PM | Attempt 2 | The attempt before failed: no answer | replica-2",
                "Batches committed | In progress | since Dec 19, 2026, 4:00:02\u{a0}PM | 2 batches committed",
                "Ingested | Pending",
            ],
            "{size:?}"
        );
        let mut last = 0.0;
        for at in 0..5 {
            let place = support::extent(&window, &Id::Region(Region::Stage(at)));
            assert!(place.top >= last, "{at} at {size:?}: {place:?}");
            last = place.bottom;
            let said = support::declared(&window, Region::Stage(at));
            for line in said.iter().flat_map(|it| it.lines()) {
                assert!(says(&window, line), "{line} isn't drawn at {size:?}");
            }
        }
        support::apart(&window, "its stages");
    }
}

/// Without a word over the work: it stands beneath the name, and goes as there is nothing more to say. What a person has open stays.
#[test]
fn what_is_said_of_the_reading_goes_as_that_succeeds_and_the_details_stay() {
    for size in SIZES {
        let mut window = running(size);
        assert!(line(&window).is_some_and(|it| it.starts_with(READING)));
        finish(&mut window, IngestState::Completed, "");
        assert_eq!(line(&window), None, "{size:?}");
        assert!(!says(&window, READ), "nothing is drawn of it");
        assert!(state(&window).shows_details(), "a person has them open");
        assert_eq!(stages(&window).len(), 5);
    }
}

/// How long is said of the ingest that the item stands by, by the events of its job alone: the service's clock is another.
#[test]
fn how_long_it_took_is_said_of_the_last_ingest_and_of_its_last_attempt() {
    let first = [
        step(1, Step::Queued),
        step(2, started(1)),
        step(3, Step::Failed(Some("no answer".to_owned()))),
        step(4, ended(IngestState::Failed, "no answer")),
        step(100, Step::Retried),
    ];
    let again = [
        step(101, Step::Queued),
        step(102, started(1)),
        step(110, Step::AttemptFailed(Some("no answer".to_owned()))),
        step(120, started(2)),
        step(125, Step::Completed),
    ];
    let done = || step(300, Step::Ingested);
    for (told, whole, processing) in [
        (
            [&first[..], &again[..], &[done()]].concat(),
            "Processed in 24s on Dec 19, 2026",
            "Processing | Complete | the last of 2 attempts took 5s | replica-2",
        ),
        // Without its job's own end there is no saying how long.
        (
            [&first[..], &again[..4], &[done()]].concat(),
            "Processed on Dec 19, 2026",
            "Processing | Complete | Attempt 2 | replica-2",
        ),
    ] {
        let mut window = at(IngestState::Completed, SIZES[0]);
        let connected = Heard::Stage(Told::Connected { missed: true });
        tell(&mut window, [connected].into_iter().chain(told));
        assert!(
            says(&window, whole),
            "{:?}",
            support::declared(&window, Region::Took)
        );
        assert_eq!(stages(&window)[2], processing);
    }
}

/// What the line over the content says of a failure, and whether there is a way to why, is what the steps say, whoever told them and
/// whatever is no longer kept.
#[test]
fn the_line_and_the_way_to_why_are_what_the_steps_say() {
    let failed = |why: &str| Step::Failed(Some(why.to_owned()));
    let over = |why: &str| ended(IngestState::Failed, why);
    let stopped = Some("It stopped at Processing.");
    let unsaved = Some("It was processed, but it couldn't be saved for search.");
    for (steps, more, why) in [
        (
            vec![failed("no model"), over("no model")],
            stopped,
            Some((2, "no model")),
        ),
        // The job alone says why, and after a week it alone says anything.
        (
            vec![failed("no model"), over("")],
            stopped,
            Some((2, "no model")),
        ),
        (vec![failed("no model")], stopped, Some((2, "no model"))),
        (
            vec![Step::Completed, over("no space")],
            unsaved,
            Some((4, "no space")),
        ),
        (vec![over("\n")], stopped, None),
        // What is told is of another run than the one that the item stands by.
        (vec![ended(IngestState::Incomplete, "2 of 3")], None, None),
        (vec![Step::Completed, Step::Ingested], None, None),
    ] {
        let mut window = at(IngestState::Failed, SIZES[0]);
        let case = format!("{steps:?}");
        let begun = [
            Heard::Stage(Told::Connected { missed: true }),
            step(0, Step::Uploaded),
            step(1, Step::Queued),
            step(2, started(1)),
            step(3, Step::Committed(1)),
        ];
        let steps = steps.into_iter().map(|it| step(9, it));
        tell(&mut window, begun.into_iter().chain(steps));
        pause(&mut window);
        let own = "Mikoshi couldn't read all of this file, so a search may miss what is in it.";
        let said = Vec::from_iter([own].into_iter().chain(more)).join(" ");
        assert_eq!(line(&window), Some(said), "{case}");
        assert_eq!(support::is_gone(&window, &WHY), why.is_none(), "{case}");
        let each = stages(&window);
        let tells = |it: &&String| it.contains(" | no ") || it.contains("2 of 3");
        let telling: Vec<_> = each.iter().filter(tells).collect();
        assert_eq!(
            telling.len(),
            usize::from(why.is_some()),
            "{case}: {each:?}"
        );
        if let Some((at, why)) = why {
            assert!(each[at].contains("Failed | Dec 19, 2026, 4:00:09\u{a0}PM"));
            assert!(each[at].contains(why), "{case}: {each:?}");
        }
        // It came that far, and nothing about it is complete.
        let batches = &each[3];
        assert!(
            batches == "Batches committed | 1 batch committed"
                || more.is_none() && batches.starts_with("Batches committed | Not known"),
            "{case}: {batches}"
        );
    }
}

/// Why is what another service answered, a page of it or a name with letters that turn the rest.
#[test]
fn a_long_reason_says_how_much_of_it_is_left_out_and_hides_nothing() {
    // The last letter that shows is one that turns the rest, and is written whole by its number.
    let reason = format!(
        "a\u{202e}b {}\u{202e}{}",
        "x".repeat(1995),
        "y".repeat(1000)
    );
    for size in SIZES {
        let mut window = at(IngestState::Running, size);
        tell(
            &mut window,
            [Heard::Stage(Told::Connected { missed: true })],
        );
        let replica = Some("w".repeat(150));
        let attempt = Some(1);
        tell(&mut window, [step(2, Step::Started { attempt, replica })]);
        finish(&mut window, IngestState::Failed, &reason);
        let said = &stages(&window)[2];
        assert!(said.contains("| a\\u202eb xxx"), "{said}");
        assert!(
            said.contains("x\\u202e\u{2026} (1000 more letters don't show.)"),
            "{said}"
        );
        assert!(
            said.ends_with("w\u{2026} (50 more letters don't show.)"),
            "{said}"
        );
        support::apart(&window, "its stages");
    }
}

/// All that happened is told again as an item opens, over some frames: here of an ingest that failed twice before.
#[test]
fn an_ingest_that_is_over_is_told_as_it_stands_and_why_once_that_is_known() {
    for (outcome, reason, first, then) in [
        (IngestState::Completed, "", READ, None),
        (
            IngestState::Failed,
            "no model",
            "Mikoshi couldn't read all of this file, so a search may miss what is in it.",
            Some(
                "Mikoshi couldn't read all of this file, so a search may miss what is in it. It stopped at Processing.",
            ),
        ),
        (
            IngestState::Cancelled,
            "a person asked for it",
            "Reading this file was cancelled, so a search may miss what is in it.",
            None,
        ),
        (
            IngestState::Incomplete,
            "",
            "Mikoshi read only part of this file, so a search may miss some of it.",
            None,
        ),
    ] {
        let mut window = answering(outcome.clone(), SIZES[1], None);
        let mut heard = Announced::default();
        heard.hear(&window);
        let told = std::mem::take(&mut heard.said);
        assert!(told.iter().any(|it| it == first), "{told:?}");
        let failed = || ended(IngestState::Failed, "no answer");
        let told = [
            Heard::Stage(Told::Connected { missed: true }),
            step(0, Step::Uploaded),
            step(1, Step::Queued),
            step(2, started(1)),
            step(4, failed()),
            step(10, Step::Retried),
            step(11, Step::Queued),
            step(12, started(2)),
            step(14, failed()),
            step(20, Step::Retried),
            step(21, Step::Queued),
            step(22, started(3)),
            step(23, Step::Committed(1)),
            step(24, ended(outcome.clone(), reason)),
            step(25, Step::Cancelled),
        ];
        for it in told {
            tell(&mut window, [it]);
            heard.hear(&window);
            assert_eq!(heard.said, [""; 0], "{outcome:?}: that is no news");
        }
        pause(&mut window);
        heard.hear(&window);
        assert_eq!(heard.said, Vec::from_iter(then), "{outcome:?}");
        // What was cancelled says so itself.
        let has_why = outcome == IngestState::Failed;
        assert_eq!(support::is_gone(&window, &WHY), !has_why, "{outcome:?}");
    }
}

#[test]
fn as_it_ends_the_focus_and_what_a_person_reads_stay_where_they_are() {
    let lines: Vec<_> = (0..200).map(|it| format!("a line <{it}>\n\n")).collect();
    for size in SIZES {
        // From the line itself, where Retry leaves it.
        let done = Ok(Outcome::Retried(IngestState::Pending));
        let mut window = answering(IngestState::Failed, size, Some(done));
        tab_to(&mut window, &RETRY);
        press(&mut window, Key::Enter);
        assert_eq!(window.app().focus(), Some(&LINE));
        support::in_view(&window, &LINE);
        stands(&mut window, IngestState::Completed);
        assert_eq!(window.app().focus(), Some(&DETAILS), "{size:?}");
        support::in_view(&window, &DETAILS);

        let mut window = running(size);
        if state(&window).has_details_over() {
            press(&mut window, Key::Escape);
        }
        assert!(line(&window).is_some());
        let listens = state(&window).listens().into_iter();
        let mut listens = listens.filter(|it| matches!(it.source, Source::Content(..)));
        let content = listens.next().unwrap_or_else(|| panic!("it isn't read"));
        let it = text(Kind::Markdown, &lines.concat(), Part::Whole, None);
        window.app_mut().app.feed_mut().state.hear(&content, it);
        rest(&mut window);
        let view = support::shows(&window, &Id::Region(Region::Listed));
        window.point(view.center());
        window.wheel(Wheel {
            points: -1500.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let line: Numbered = line_at(&window, view.top + 40.0).unwrap_or_else(|| panic!("no line"));
        finish(&mut window, IngestState::Completed, "");
        assert!(self::line(&window).is_none());
        let now = top_of(&window, &line);
        assert!(
            now.is_some_and(|now| (now - line.2).abs() < 1.5),
            "{size:?}: {line:?} is at {now:?}"
        );
    }
}

#[test]
fn a_stage_that_changes_is_told_once_and_a_batch_never() {
    let mut window = at(IngestState::Running, SIZES[0]);
    let mut heard = Announced::default();
    let first = [
        Heard::Stage(Told::Connected { missed: true }),
        step(0, Step::Uploaded),
        step(1, Step::Queued),
    ];
    heard.hear(&window);
    heard.said.clear();
    for it in first {
        tell(&mut window, [it]);
        heard.hear(&window);
        assert_eq!(heard.said, [""; 0], "it isn't news yet");
    }
    pause(&mut window);
    heard.hear(&window);
    assert_eq!(
        std::mem::take(&mut heard.said),
        [format!("{READING} Queued.")]
    );
    let mut told = |window: &mut Window, second, it| {
        tell(window, [step(second, it)]);
        heard.hear(window);
        std::mem::take(&mut heard.said)
    };
    assert_eq!(
        told(&mut window, 2, started(1)),
        [format!("{READING} Processing.")]
    );
    for batch in 1..=200 {
        assert_eq!(told(&mut window, 3, Step::Committed(batch)), [""; 0]);
    }
    assert!(stages(&window)[3].ends_with("200 batches committed"));
    assert_eq!(
        told(&mut window, 9, started(2)),
        [format!("{READING} Processing, attempt 2.")]
    );
    assert_eq!(
        told(&mut window, 9, Step::Failed(Some("no model".to_owned()))),
        [format!("{READING} Processing failed.")]
    );
    assert_eq!(
        told(&mut window, 9, ended(IngestState::Failed, "no model")),
        [""; 0]
    );
    stands(&mut window, IngestState::Failed);
    heard.hear(&window);
    assert!(heard.said.len() == 1 && heard.said[0].ends_with("It stopped at Processing."));
    let ingest = window.app().page().find(&LINE);
    assert_eq!(ingest.and_then(|it| it.role), Some(Role::Status));
}

#[test]
fn where_nothing_is_known_of_them_or_no_more_is_heard_that_is_said() {
    for size in SIZES {
        let mut window = at(IngestState::Completed, size);
        let said = |window: &Window| {
            let said = support::declared(window, Region::Unheard);
            let said = said.unwrap_or_default();
            assert!(support::extent(window, &Id::Region(Region::Unheard)).height() > 0.0);
            said
        };
        assert_eq!(said(&window), "Reading the stages\u{2026}");
        tell(
            &mut window,
            [Heard::Stage(Told::Connected { missed: true })],
        );
        assert_eq!(said(&window), "Reading the stages\u{2026}", "they may come");
        pause(&mut window);
        assert!(said(&window).starts_with("Some details are no longer kept"));
        let known = stages(&window);
        // When the item was made, which is no event.
        assert_eq!(
            known[0],
            "Uploaded | Complete | Dec 19, 2026, 4:00:00\u{a0}PM"
        );
        let rest = ["Queued", "Processing", "Batches committed", "Ingested"];
        let rest = rest.map(|name| format!("{name} | Complete | Its time is no longer kept"));
        assert_eq!(known[1..], rest, "nothing is said to be under way");

        // An event that can't be read leaves the rest as it was.
        let mut window = running(size);
        let before = stages(&window);
        let odd = Unreadable {
            id: Some("started".to_owned()),
            reason: "odd".to_owned(),
        };
        tell(&mut window, [Heard::Stage(Told::Event(Err(odd)))]);
        assert_eq!(stages(&window), before);
        assert_eq!(support::declared(&window, Region::Unheard), None);
        tell(&mut window, [Heard::Stage(Told::Reconnecting)]);
        assert_eq!(said(&window), "Reconnecting\u{2026}");
        assert_eq!(stages(&window), before, "what was heard stays");
        let lost = ServiceError::Network("the connection was lost".to_owned());
        tell(&mut window, [Heard::Stage(Told::Lost(lost.into()))]);
        assert!(said(&window).starts_with("What happens isn't heard now. "));
        assert_eq!(stages(&window), before, "what was heard stays");
        tell(&mut window, [Heard::Lost]);
        assert!(said(&window).starts_with("What happens from here on isn't heard"));
        assert_eq!(stages(&window), before);
    }
}

/// That a file couldn't be read, and at which step, stands over its content without a press. The service's own words, which can be as
/// long as a page, are one press away, and so is having it done again.
#[test]
fn a_reading_that_failed_says_at_which_step_and_leads_to_why() {
    let said = "Mikoshi couldn't read all of this file, so a search may miss what is in it. It stopped at Processing.";
    for size in SIZES {
        let mut window = answering(IngestState::Running, size, None);
        let begun = [
            Heard::Stage(Told::Connected { missed: true }),
            step(2, started(1)),
        ];
        tell(&mut window, begun);
        finish(&mut window, IngestState::Failed, "no model\nat 0");
        assert!(support::is_gone(&window, &WHY), "more may come still");
        pause(&mut window);
        assert_eq!(line(&window).as_deref(), Some(said), "{size:?}");
        assert!(says(&window, said) && !says(&window, "no model"));

        let own = support::whole(&window, &LINE);
        let [why, again] = [&WHY, &RETRY].map(|it| support::whole(&window, it));
        assert!(why.right < again.left && why.top == again.top, "{size:?}");
        let is_phone = size.0 < 500.0;
        assert_eq!(why.top >= own.bottom, is_phone, "{size:?}: beneath");
        assert_eq!(why.left >= own.right, !is_phone, "{size:?}: or beside");
        let name = |id| support::heard(&window, id).unwrap().label;
        assert_eq!(name(&WHY).as_deref(), Some("See why"));
        assert_eq!(name(&RETRY).as_deref(), Some("Process again"));
        let of = support::heard(&window, &WHY).unwrap().description;
        assert_eq!(of.as_deref(), Some("Why not all of this file was read"));

        // Also where another tab shows beside the content already, and by the keyboard.
        for opens_first in [false, true] {
            window.app_mut().app.ask(Command::ShowTab(Tab::Metadata));
            window.app_mut().app.ask(Command::ToggleDetails);
            rest(&mut window);
            assert!(!state(&window).shows_details());
            if opens_first && state(&window).details_fit() == Fit::Beside {
                press(&mut window, Key::Char('i'));
            }
            tab_to(&mut window, &WHY);
            press(&mut window, Key::Enter);
            assert!(state(&window).shows_details(), "{size:?}");
            assert_eq!(window.app().focus(), Some(&TABS), "{size:?}");
            let said = stages(&window).join("\n");
            let mut why = said.lines().filter(|it| it.contains("no model | at 0"));
            assert!(why.next().is_some_and(|it| it.starts_with("Processing")));
            assert_eq!(why.next(), None, "it is said once: {said}");
            // Its key gives the focus back to where they came from, wherever in the details it was.
            window.tab(false);
            rest(&mut window);
            press(&mut window, Key::Char('i'));
            assert!(!state(&window).shows_details(), "{size:?}");
            assert_eq!(window.app().focus(), Some(&WHY), "{size:?}");
        }
    }
}

/// The button comes as the reading fails, and goes as another client has it done again. A press that began before either is for
/// nothing.
#[test]
fn a_press_during_which_the_button_comes_or_goes_does_nothing() {
    for size in SIZES {
        let failed = |window: &mut Window| finish(window, IngestState::Failed, "no model");
        let mut window = answering(IngestState::Failed, size, None);
        let at = support::whole(&window, &RETRY).center();
        window.point(at);
        window.button(at, false, true);
        window.frame();
        stands(&mut window, IngestState::Running);
        window.button(at, false, false);
        rest(&mut window);
        assert_eq!(
            (asked(&mut window), support::is_gone(&window, &RETRY)),
            (0, true)
        );

        window.button(at, false, true);
        window.frame();
        failed(&mut window);
        window.button(at, false, false);
        rest(&mut window);
        assert!(!support::is_gone(&window, &RETRY), "{size:?}");
        assert_eq!(asked(&mut window), 0, "{size:?}");
        assert!(!state(&window).shows_details(), "{size:?}");
    }
}

#[test]
fn a_doubled_press_on_retry_starts_it_once() {
    let done = || Some(Ok(Outcome::Retried(IngestState::Pending)));
    for size in SIZES {
        for state in [
            IngestState::Failed,
            IngestState::Cancelled,
            IngestState::Incomplete,
        ] {
            // Its answer is there by the second press, or comes after it.
            for retry in [done(), None] {
                let answered = |window: &mut Window| {
                    window.app_mut().app.feed_mut().answer.retry = done();
                    rest(window);
                    assert_eq!(asked(window), 1, "{state:?} at {size:?}, {retry:?}");
                    assert!(support::is_gone(window, &RETRY));
                };
                let mut window = answering(state.clone(), size, retry.clone());
                tab_to(&mut window, &RETRY);
                press(&mut window, Key::Enter);
                press(&mut window, Key::Enter);
                answered(&mut window);
                assert!(line(&window).is_some(), "it goes on");
                assert_eq!(window.app().focus(), Some(&LINE));
                support::in_view(&window, &LINE);
                let mut window = answering(state.clone(), size, retry.clone());
                let place = support::whole(&window, &RETRY).center();
                window.click(place);
                window.click(place);
                answered(&mut window);
                let shows = window.app().app.state().shows_details();
                assert!(!shows, "nothing took its place");
            }
        }
        let window = at(IngestState::Completed, size);
        assert!(support::is_gone(&window, &RETRY), "nothing to retry");
    }
}

#[test]
fn a_retry_that_was_refused_or_got_no_answer_says_so_and_can_be_tried_again() {
    let refused = r#"{"status": 409, "title": "Conflict", "detail": "The ingest is running."}"#;
    let refused: Problem = serde_json::from_str(refused).unwrap_or_else(|it| panic!("{it}"));
    let refused = Error::from(ServiceError::Refused(refused));
    let lost = Error::from(ServiceError::Network("the connection was lost".to_owned()));
    for (error, words) in [
        (refused, "The ingest is running."),
        (lost, "No answer came, so it may have been done"),
    ] {
        for size in SIZES {
            let trouble = Trouble::Failed(error.clone());
            let mut window = answering(IngestState::Failed, size, Some(Err(trouble)));
            go_to(&mut window, &RETRY);
            press(&mut window, Key::Enter);
            let is_said = {
                let mut notices = state(&window).notices().iter();
                notices.any(|it| it.1.text.contains(words))
            };
            assert!(is_said, "{words} at {size:?}");
            assert_eq!(window.app().focus(), Some(&RETRY));
            press(&mut window, Key::Enter);
            assert_eq!(asked(&mut window), 2);
            // It was done all the same: the stages tell.
            tell(
                &mut window,
                [
                    Heard::Stage(Told::Connected { missed: true }),
                    step(0, Step::Uploaded),
                    step(1, ended(IngestState::Failed, "no model")),
                    step(9, Step::Retried),
                ],
            );
            stands(&mut window, IngestState::Pending);
            assert!(line(&window).is_some_and(|it| it.starts_with("Mikoshi hasn't begun")));
            assert!(support::is_gone(&window, &RETRY));
        }
    }
}

/// After a week the service has what the job told and nothing of its own. That is said once, over the stages, as soon as it is
/// known that no more comes, and no stage is said to wait for what is over.
#[test]
fn what_is_no_longer_kept_of_an_ingest_that_is_over_is_said_so() {
    const LOST: &str =
        "Some details are no longer kept: the service keeps what happened for a week only.";
    let job = || {
        [
            Heard::Stage(Told::Connected { missed: true }),
            step(1, Step::Queued),
            step(2, started(1)),
            step(31, Step::Completed),
        ]
    };
    for (outcome, stands) in [
        (IngestState::Completed, "Complete"),
        (IngestState::Failed, "Not known"),
    ] {
        for size in SIZES {
            let mut window = at(outcome.clone(), size);
            tell(&mut window, job());
            let kept = [
                "Queued | Complete | Dec 19, 2026, 4:00:01\u{a0}PM",
                "Processing | Complete | took 29s | replica-1",
            ];
            let plain = [
                "Uploaded | Complete | Dec 19, 2026, 4:00:00\u{a0}PM".to_owned(),
                kept[0].to_owned(),
                kept[1].to_owned(),
                format!("Batches committed | {stands} | Its time is no longer kept"),
                format!("Ingested | {stands} | Its time is no longer kept"),
            ];
            assert_eq!(stages(&window), plain);
            assert!(!says(&window, LOST), "more may come still");
            pause(&mut window);
            assert_eq!(stages(&window), plain);
            assert!(says(&window, LOST), "{size:?}");
            // Its mark says no more than its words: no number, as of a stage that is still to come.
            let top = support::painted(&window, "Uploaded").unwrap().top;
            let marks = |sign: &str| {
                let own = support::texts(&window).filter(|it| it.rect.top > top);
                own.filter(|it| it.text == sign).count()
            };
            let unknown = if stands == "Not known" { 2 } else { 0 };
            assert_eq!((marks("?"), marks("4"), marks("5")), (unknown, 0, 0));
            support::apart(&window, "its stages");
        }
    }
}
