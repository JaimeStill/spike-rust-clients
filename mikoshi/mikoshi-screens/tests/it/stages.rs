//! The stages of a file's ingest as a person meets them: what they say, that they open by themselves and fold by a person, and what is
//! told of them; and an ingest that is started again.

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
use mikoshi_state::focus::InView;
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
const SIZES: [(f32, f32); 2] = [(1280.0, 720.0), (390.0, 844.0)];
const TOGGLE: Id = Id::View(InView::Stages);
const RETRY: Id = Id::View(InView::Retry);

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

fn at(ingest: IngestState, size: (f32, f32)) -> Window {
    answering(ingest, size, None)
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
    tell(window, [step(40, ended(outcome.clone(), reason))]);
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

fn is_open(window: &Window) -> bool {
    let name = support::declared(window, Region::Stages);
    assert_eq!(
        name.is_some(),
        !support::is_gone(window, &Id::Region(Region::Stages))
    );
    let button = window.app().page().find(&TOGGLE).map(|it| it.name);
    let expected = if name.is_some() {
        "Hide the stages"
    } else {
        "Show the stages"
    };
    assert_eq!(button.as_deref(), Some(expected));
    name.is_some()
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
                "Processing | In progress | since Dec 19, 2026, 4:01:05\u{a0}PM | Attempt 2 | replica-2 | The attempt before failed: no answer",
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

/// What was open while a person watched stays, so that they see the last of it. They fold it, or leave.
#[test]
fn they_stand_open_as_it_ends_until_a_person_folds_them_or_leaves() {
    let end = |window: &mut Window| finish(window, IngestState::Completed, "");
    for size in SIZES {
        let mut window = running(size);
        assert!(is_open(&window), "it runs");
        end(&mut window);
        assert!(is_open(&window), "it ended as they were watched");
        for command in [Command::Open(Location::HOME), Command::Back] {
            window.app_mut().app.ask(command);
            rest(&mut window);
        }
        assert!(!is_open(&window), "it is over as they come back");

        // The person closed them, and they stay so as more comes, and as it ends.
        for ends_now in [true, false] {
            let mut window = running(size);
            tab_to(&mut window, &TOGGLE);
            press(&mut window, Key::Enter);
            assert!(!is_open(&window));
            tell(&mut window, [step(9, Step::Committed(1))]);
            assert!(!is_open(&window));
            if ends_now {
                end(&mut window);
                assert!(!is_open(&window));
                continue;
            }
            press(&mut window, Key::Space);
            assert!(is_open(&window));
            end(&mut window);
            assert!(is_open(&window));
            assert_eq!(window.app().focus(), Some(&TOGGLE));
            window.click(support::whole(&window, &TOGGLE).center());
            rest(&mut window);
            assert!(!is_open(&window));
        }
    }
}

/// The end comes between a press going down and up: the button is in its place still, and does what it said.
#[test]
fn a_press_on_hide_as_the_ingest_ends_folds_them() {
    for size in SIZES {
        let mut window = running(size);
        let at = support::whole(&window, &TOGGLE).center();
        window.point(at);
        window.button(at, false, true);
        window.frame();
        finish(&mut window, IngestState::Completed, "");
        assert_eq!(support::whole(&window, &TOGGLE).center().y, at.y);
        window.button(at, false, false);
        rest(&mut window);
        assert!(!is_open(&window), "{size:?}");
        window.click(support::whole(&window, &TOGGLE).center());
        rest(&mut window);
        assert!(is_open(&window), "a press of its own shows them");
    }
}

/// All that happened is told again as an item opens, over some frames: here of an ingest that failed twice before.
#[test]
fn an_ingest_that_is_over_is_told_as_it_stands_and_opens_its_stages_where_it_can_be_retried() {
    for (outcome, reason, opens, stands) in [
        (IngestState::Completed, "", false, None),
        (
            IngestState::Failed,
            "no model",
            true,
            Some("Ingest: failed. no model"),
        ),
        // That it was cancelled is said by how it ended.
        (IngestState::Cancelled, "", true, None),
        (IngestState::Incomplete, "", true, None),
    ] {
        let mut window = at(outcome.clone(), SIZES[1]);
        assert_eq!(is_open(&window), opens, "{outcome:?}");
        let mut heard = Announced::default();
        heard.hear(&window);
        let first = std::mem::take(&mut heard.said);
        let plain = format!("Ingest: {}", outcome.as_str());
        assert!(first.contains(&plain), "{first:?}");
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
        ];
        for it in told {
            tell(&mut window, [it]);
            assert_eq!(is_open(&window), opens, "{outcome:?}");
            heard.hear(&window);
            assert_eq!(heard.said, [""; 0], "{outcome:?}: that is no news");
        }
        pause(&mut window);
        heard.hear(&window);
        assert_eq!(heard.said, Vec::from_iter(stands), "{outcome:?}");
    }
}

#[test]
fn as_it_ends_the_focus_and_what_a_person_reads_stay_where_they_are() {
    let lines: Vec<_> = (0..200).map(|it| format!("a line <{it}>\n\n")).collect();
    for size in SIZES {
        let mut window = running(size);
        go_to(&mut window, &TOGGLE);
        finish(&mut window, IngestState::Completed, "");
        assert!(is_open(&window));
        assert_eq!(window.app().focus(), Some(&TOGGLE));
        support::in_view(&window, &TOGGLE);

        // From the stages themselves, where Retry leaves it.
        let done = Ok(Outcome::Retried(IngestState::Pending));
        let mut window = answering(IngestState::Failed, size, Some(done));
        tab_to(&mut window, &RETRY);
        press(&mut window, Key::Enter);
        let whole = Id::Region(Region::Stages);
        assert_eq!(window.app().focus(), Some(&whole));
        stands(&mut window, IngestState::Completed);
        assert!(is_open(&window));
        assert_eq!(window.app().focus(), Some(&whole), "{size:?}");
        support::in_view(&window, &whole);

        let mut window = running(size);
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
        assert!(is_open(&window));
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
        ["Ingest: running. Queued."]
    );
    let mut told = |window: &mut Window, second, it| {
        tell(window, [step(second, it)]);
        heard.hear(window);
        std::mem::take(&mut heard.said)
    };
    assert_eq!(
        told(&mut window, 2, started(1)),
        ["Ingest: running. Processing."]
    );
    for batch in 1..=200 {
        assert_eq!(told(&mut window, 3, Step::Committed(batch)), [""; 0]);
    }
    assert!(stages(&window)[3].ends_with("200 batches committed"));
    assert_eq!(
        told(&mut window, 9, started(2)),
        ["Ingest: running. Processing, attempt 2."]
    );
    assert_eq!(
        told(&mut window, 9, Step::Failed(Some("no model".to_owned()))),
        ["Ingest: running. Processing failed."]
    );
    assert_eq!(
        told(&mut window, 9, ended(IngestState::Failed, "no model")),
        [""; 0]
    );
    stands(&mut window, IngestState::Failed);
    heard.hear(&window);
    assert_eq!(heard.said, ["Ingest: failed. no model"]);
    let ingest = window.app().page().find(&Id::Region(Region::Fact(4)));
    assert_eq!(ingest.and_then(|it| it.role), Some(Role::Status));
}

#[test]
fn where_nothing_is_known_of_them_or_no_more_is_heard_that_is_said() {
    for size in SIZES {
        let mut window = at(IngestState::Completed, size);
        assert!(!is_open(&window));
        go_to(&mut window, &TOGGLE);
        press(&mut window, Key::Enter);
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
        assert!(said(&window).starts_with("Nothing is known of its stages"));
        assert!(stages(&window).is_empty());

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
                assert!(is_open(&window), "it goes on");
                let stages = Id::Region(Region::Stages);
                assert_eq!(window.app().focus(), Some(&stages));
                support::in_view(&window, &TOGGLE);
                let mut window = answering(state.clone(), size, retry.clone());
                let place = support::whole(&window, &RETRY).center();
                let toggle = support::whole(&window, &TOGGLE);
                window.click(place);
                window.click(place);
                answered(&mut window);
                assert!(is_open(&window), "nothing to press took its place");
                assert_eq!(support::whole(&window, &TOGGLE), toggle);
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
            assert!(is_open(&window));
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
            if !is_open(&window) {
                tab_to(&mut window, &TOGGLE);
                press(&mut window, Key::Enter);
            }
            let kept = [
                "Queued | Complete | Dec 19, 2026, 4:00:01\u{a0}PM",
                "Processing | Complete | Dec 19, 2026, 4:00:31\u{a0}PM, took 29s | replica-1",
            ];
            let plain = [
                "Uploaded | Complete".to_owned(),
                kept[0].to_owned(),
                kept[1].to_owned(),
                format!("Batches committed | {stands}"),
                format!("Ingested | {stands}"),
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
