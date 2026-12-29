//! What a person keeps of a chat: the session, its answers as analyses, and where an analysis says it came from, by the
//! keyboard and the pointer, and as a tool is told of them.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::organize::{self, failed};
use crate::support::{self, go_to, in_view, open_at, press, rest, says, start, tab_to};
use mikoshi_domain::chat::Transcript;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::{Part, Preview, Text};
use mikoshi_domain::error::Error;
use mikoshi_domain::events;
use mikoshi_domain::id::{ItemId, SessionId};
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{PDF, SHARE, TOUR, item, occurrence};
use mikoshi_fixture::chat::{self as fixture, AGENT, Held, SESSION, answered, asked, numbered};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Change, Command, Field, Refusal, Task};
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Gone, Heard, Names, Outcome, Request, Source, Trouble};
use mikoshi_state::settings::TextSize;
use mikoshi_state::view::Lead;
use native_contract::Driver;
use native_core::error::Error as ServiceError;
use native_frame::App;
use native_interface::Key;
use native_surface::Point;
use serde_json::{Value, json};

type Shown = support::Shown<Service>;

const SIZES: [(f32, f32); 3] = [(1280.0, 720.0), (390.0, 844.0), (390.0, 500.0)];
const LONG_NAME: &str = "Aufbewahrungsfristen-der-Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut-im-Nordhafen-am-Kai.md";

/// The state over a session and its analyses, which are kept as the service keeps them.
struct Service {
    held: Held,
    /// What the session is called, where it was given a name.
    name: Option<String>,
    /// The turn and the name of each analysis.
    analyses: Vec<(u32, String)>,
    /// Whether an answer to a change comes.
    is_silent: bool,
    /// Whether the next answer to a change is lost, and whether anything can be looked for since.
    loses: bool,
    /// Whether it deletes a session by its age, as an older service does.
    is_older: bool,
    /// The chats that it was told to delete.
    deleted: Vec<SessionId>,
    /// Why the next change isn't made.
    refuses: Option<&'static str>,
    /// Where the item that shows came from, and whether what that names is gone.
    origin: Value,
    has_lost: bool,
}

impl Service {
    fn analysis(&self, at: usize) -> String {
        item(
            &numbered(300 + u32::try_from(at).unwrap()),
            &self.analyses[at].1,
        )
    }

    /// The session as a read of it gives.
    fn transcript(&self) -> Transcript {
        let read = fixture::transcript(SESSION, &self.held);
        let mut read: Value = serde_json::from_str(&read).unwrap();
        if let Some(name) = &self.name {
            read["name"] = json!(name);
        }
        if self.is_older {
            read.as_object_mut().unwrap().remove("expires_at");
        }
        serde_json::from_value(read).unwrap()
    }

    fn change(&mut self, change: &Change) -> Result<Outcome, Trouble> {
        if let Some(why) = self.refuses.take() {
            let body = json!({ "detail": why }).to_string();
            return Err(Trouble::Failed(failed((400, body))));
        }
        let outcome = match change {
            Change::RenameSession(_, _, name) => {
                self.name = Some(name.as_str().to_owned());
                Outcome::SessionRenamed(Box::new(self.transcript().session))
            }
            Change::DeleteSession(_, session) => {
                self.deleted.push(*session);
                Outcome::SessionDeleted
            }
            Change::SaveAnswer { seq, name, .. } => {
                let name = name.clone().unwrap_or(format!("answer-{seq}.md"));
                self.analyses.push((*seq, name));
                let made = self.analysis(self.analyses.len() - 1);
                Outcome::AnswerSaved(Box::new(serde_json::from_str(&made).unwrap()))
            }
            other => panic!("{other:?}"),
        };
        if self.loses {
            return Err(Trouble::Failed(lost()));
        }
        Ok(outcome)
    }
}

impl support::Service for Service {
    fn answer(&mut self, request: &Request) -> Option<Answer> {
        Some(match request {
            Request::Session(..) => Answer::Session(Box::new(Ok(self.transcript()))),
            Request::Change(..) if self.is_silent => return None,
            Request::Change(change, _) => Answer::Change(self.change(change)),
            Request::SavedAs(..) if self.loses => Answer::SavedAs(Err(lost())),
            Request::SavedAs(_, _, seq) => {
                let saved = (0..).zip(&self.analyses).filter(|(_, it)| it.0 == *seq);
                let saved = saved
                    .map(|(at, it): (u32, _)| (numbered(300 + at).parse().unwrap(), it.1.clone()));
                Answer::SavedAs(Ok(saved.collect()))
            }
            Request::Item(_) => {
                let own = item(PDF, "kept.md").replace("application/pdf", "text/markdown");
                let mut own: Value = serde_json::from_str(&own).unwrap();
                own["type"] = json!("analysis");
                own["origin"] = self.origin.clone();
                let detail: ItemDetail = serde_json::from_value(own).unwrap();
                Answer::Item(Box::new(Ok(detail)))
            }
            Request::Names(_, contexts, items) if self.has_lost => Answer::Names(Names {
                gone: Gone {
                    contexts: contexts.clone(),
                    items: items.clone(),
                },
                ..Names::default()
            }),
            Request::Names(_, _, items) => Answer::Names(Names {
                items: items.iter().map(|it| (*it, LONG_NAME.to_owned())).collect(),
                ..Names::default()
            }),
            _ => return None,
        })
    }
}

fn lost() -> Error {
    Error::Service(ServiceError::Timeout)
}

fn at(location: &str, size: (f32, f32), text: TextSize, origin: (Value, bool)) -> Shown {
    let place = Location::read(&format!("/contexts/{SHARE}/{location}"));
    open_at(start(place, text), over(origin, false), size)
}

/// The service with a session of three turns.
fn over(origin: (Value, bool), is_older: bool) -> Service {
    let long = "Kept for **seven** years, see [the agreement](https://example.com/a). ".repeat(20);
    let turns = [long.as_str(), "No.", "Perhaps."];
    let turns = (1..)
        .zip(turns)
        .map(|(seq, said)| fixture::turn(seq, &[asked("a"), answered(said)]));
    let held = Held {
        turns: turns.collect(),
        ..Held::default()
    };
    Service {
        held,
        name: None,
        analyses: Vec::new(),
        is_silent: false,
        loses: false,
        is_older,
        deleted: Vec::new(),
        refuses: None,
        origin: origin.0,
        has_lost: origin.1,
    }
}

fn chatting(size: (f32, f32), text: TextSize) -> Shown {
    at(&format!("chat/{SESSION}"), size, text, (Value::Null, false))
}

/// The dialog of the session's answers.
fn listing(size: (f32, f32), text: TextSize) -> Shown {
    let mut window = chatting(size, text);
    window.app_mut().app.ask(Command::Begin(Task::Answers));
    rest(&mut window);
    window
}

fn service(window: &mut Shown) -> &mut Service {
    &mut window.app_mut().app.feed_mut().answer
}

fn largest() -> TextSize {
    *TextSize::ALL.last().unwrap()
}

const NAME: fn(u32) -> Id = |seq| Id::Dialog(InDialog::AnswerName(seq));
const SAVE: fn(u32) -> Id = |seq| Id::Dialog(InDialog::Answer(seq));
const SAVED: fn(u32) -> Id = |seq| Id::Dialog(InDialog::SavedAs(seq));

/// From the bar to the new name over the chat, by the keyboard alone. The dialog opens in the field, with the name that the chat
/// has chosen in it, so that what is typed takes its place.
#[test]
fn a_chat_is_renamed_by_the_keyboard_from_its_bar() {
    let mut window = chatting(SIZES[0], TextSize::default());
    let rename = Id::View(InView::Rename);
    tab_to(&mut window, &rename);
    press(&mut window, Key::Enter);
    let subject = support::words(&window, Region::Subject).unwrap();
    assert!(subject.starts_with("Rename Chat of "), "{subject}");
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Name)));
    window.text("Years to keep");
    rest(&mut window);
    press(&mut window, Key::Enter);
    let kept = service(&mut window).name.clone();
    assert_eq!(kept.as_deref(), Some("Years to keep"));
    assert!(support::says(&window, "Years to keep"));
    assert_eq!(window.app().focus(), Some(&rename));
}

/// Whoever renames a chat from the menu is on its button again after that. What fits beside the name goes by the room alone, however
/// long the name is, so that a new one puts no action into the menu and takes none out.
#[test]
fn a_new_name_of_any_length_leaves_the_bar_and_the_focus_as_they_were() {
    let mut window = chatting((390.0, 844.0), largest());
    let before = support::actions(&window);
    assert!(before.1.iter().any(|it| it.0 == "Rename"), "{before:?}");
    for name in [LONG_NAME, "a"] {
        support::act(&mut window, &Id::View(InView::Rename), "Rename");
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Name)));
        window.text(name);
        press(&mut window, Key::Enter);
        rest(&mut window);
        assert!(support::says(&window, name), "{name}");
        assert_eq!(support::actions(&window), before, "{name}");
        assert_eq!(window.app().focus(), Some(&Id::More), "{name}");
    }
}

/// A person types a name where the dialog opens, and Enter saves it. The next is saved under the name the field shows, by
/// its button.
#[test]
fn an_answer_is_saved_by_the_keyboard_under_the_name_that_is_typed_or_the_one_that_shows() {
    let mut window = listing(SIZES[0], TextSize::default());
    assert_eq!(window.app().focus(), Some(&NAME(1)));
    let node = support::heard(&window, &NAME(1)).unwrap();
    let (name, about) = (node.label.unwrap(), node.description);
    assert_eq!(name, "Analysis name for answer 1");
    assert_eq!(about.as_deref(), Some("answer-1.md"));
    assert_eq!(
        support::words(&window, Region::Answer(2)).unwrap(),
        "Turn 2: No."
    );
    window.text("years.md");
    rest(&mut window);
    press(&mut window, Key::Enter);
    let kept = |window: &mut Shown| service(window).analyses.clone();
    assert_eq!(kept(&mut window), [(1, "years.md".to_owned())]);
    // The field is gone, and the button in its row has the focus, so that a second Enter does nothing.
    assert_eq!(window.app().focus(), Some(&SAVE(1)));
    press(&mut window, Key::Enter);
    assert_eq!(kept(&mut window).len(), 1);
    assert_eq!(
        support::words(&window, Region::SavedAs(1)).unwrap(),
        "Saved as"
    );
    assert_eq!(
        support::heard(&window, &SAVED(1)).unwrap().label.unwrap(),
        "years.md"
    );
    tab_to(&mut window, &SAVE(2));
    press(&mut window, Key::Enter);
    assert_eq!(kept(&mut window)[1..], [(2, "answer-2.md".to_owned())]);
    tab_to(&mut window, &SAVED(2));
    press(&mut window, Key::Enter);
    let item = window.app().app.state().location();
    let made: ItemId = numbered(301).parse().unwrap();
    assert!(
        matches!(item, Location::Item { item, .. } if item == made),
        "{item:?}"
    );
}

/// The second press of a double click comes after the first one's answer is saved. It lands on the same button, which does
/// nothing then, whatever the window and the text, and no other row has moved.
#[test]
fn a_doubled_press_saves_an_answer_once() {
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let mut window = listing(size, text);
            let at = support::whole(&window, &SAVE(1));
            let next = support::extent(&window, &Id::Region(Region::Answer(2)));
            for _ in 0..3 {
                window.click(at.corner().moved(12.0, at.height() / 2.0));
                rest(&mut window);
            }
            assert_eq!(service(&mut window).analyses.len(), 1, "{size:?} {text:?}");
            let now = support::whole(&window, &SAVE(1));
            assert_eq!(now.corner(), at.corner(), "{size:?} {text:?}");
            assert_eq!(
                support::extent(&window, &Id::Region(Region::Answer(2))),
                next
            );
            let why = support::heard(&window, &SAVE(1)).unwrap().description;
            assert!(why.unwrap().contains("saved already"));
        }
    }
}

/// However wide the window and large the text, each row's words are on two lines at most and in the body, its button is
/// whole, and a name longer than its place breaks.
#[test]
fn every_row_fits_its_place() {
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let mut window = listing(size, text);
            let told = |what: &str| format!("{size:?} {text:?}: {what}");
            let row = support::extent(&window, &Id::Region(Region::Answer(1)));
            let begins = support::texts(&window)
                .find(|it| it.text.ends_with('\u{2026}') && row.contains(it.rect.center()))
                .unwrap();
            assert_eq!(begins.lines.len(), 2, "{}", told("two lines"));
            let row = Id::Region(Region::Answer(1));
            assert_eq!(support::icons_in(&window, &row), 0);
            assert!(!begins.text.contains("**"));
            let write = Command::Write(Field::AnswerName(1), LONG_NAME.to_owned());
            window.app_mut().app.ask(write);
            rest(&mut window);
            press(&mut window, Key::Enter);
            let body = support::whole(&window, &Id::Region(Region::Body));
            let button = support::extent(&window, &SAVE(1));
            let link = support::extent(&window, &SAVED(1));
            for own in [button, link] {
                let is_in = own.left >= body.left && own.right <= body.right;
                assert!(is_in, "{}", told("across"));
            }
            let is_apart = link.right <= button.left || link.bottom <= button.top;
            assert!(is_apart, "{}", told("apart"));
            let next = support::extent(&window, &Id::Region(Region::Answer(2)));
            assert!(
                next.top >= link.bottom.max(button.bottom),
                "{}",
                told("under it")
            );
        }
    }
}

/// A refusal stands under the answer it is about, in view, with the name as it was typed. An answer whose save may have been
/// done says so, and why it can't be saved again, until somebody knows.
#[test]
fn what_went_wrong_stands_under_its_answer() {
    let all = SIZES.map(|size| [(size, TextSize::default()), (size, largest())]);
    for (size, text) in all.concat() {
        let mut window = listing(size, text);
        go_to(&mut window, &NAME(2));
        window.text("no.md");
        rest(&mut window);
        service(&mut window).refuses = Some("the turn has no answer text");
        press(&mut window, Key::Enter);
        let said = support::words(&window, Region::Trouble).unwrap();
        assert_eq!(
            said,
            "Saving answer 2: Refused: the turn has no answer text."
        );
        assert_eq!(window.app().app.said(), None, "the alert tells it alone");
        let why = window.app().whole(&Id::Region(Region::Trouble));
        let why = why.unwrap_or_else(|| panic!("{size:?} {text:?}: it is out of view"));
        assert!(
            why.top >= support::whole(&window, &SAVE(2)).bottom,
            "{size:?}"
        );
        assert_eq!(window.app().app.state().answer_name(2), "no.md");

        service(&mut window).loses = true;
        press(&mut window, Key::Enter);
        let said = support::words(&window, Region::Trouble).unwrap();
        assert!(said.contains("may have been done"), "{said}");
        // Closed and opened again there is no trouble, and the button still says why it waits.
        window.app_mut().app.ask(Command::Close);
        window.app_mut().app.ask(Command::Begin(Task::Answers));
        rest(&mut window);
        assert_eq!(support::words(&window, Region::Trouble), None);
        let why = support::heard(&window, &SAVE(2)).unwrap().description;
        assert!(why.unwrap().contains("Nobody knows yet"));
        assert!(says(&window, "Nobody knows yet"));
        service(&mut window).loses = false;
        window.app_mut().app.ask(Command::Close);
        window.app_mut().app.ask(Command::Reload);
        window.app_mut().app.ask(Command::Begin(Task::Answers));
        rest(&mut window);
        assert_eq!(
            support::heard(&window, &SAVED(2)).unwrap().label.unwrap(),
            "no.md",
            "{size:?}"
        );
        assert_eq!(service(&mut window).analyses.len(), 1);
    }
}

/// While one is on its way, no other is sent, and no name changes.
#[test]
fn an_answer_on_its_way_holds_the_others() {
    let mut window = listing(SIZES[0], TextSize::default());
    service(&mut window).is_silent = true;
    press(&mut window, Key::Enter);
    for id in [NAME(1), SAVE(1), NAME(2), SAVE(2)] {
        let about = support::heard(&window, &id).unwrap().description;
        let busy = Refusal::Busy.to_string();
        assert!(about.unwrap().contains(&busy), "{id:?}");
    }
}

/// The dialog of a chat's delete is drawn as every other one is, and leaves the person at the chats of its context.
#[test]
fn a_chat_is_deleted_after_what_goes_with_it_is_said() {
    let confirm = Id::Dialog(InDialog::Confirm);
    for size in SIZES {
        let mut window = chatting(size, TextSize::default());
        let (context, session) = (SHARE.parse().unwrap(), SESSION.parse().unwrap());
        let begin = Command::Begin(Task::DeleteChat(context, session));
        window.app_mut().app.ask(begin);
        rest(&mut window);
        let subject = support::words(&window, Region::Subject).unwrap();
        assert_eq!(subject, "Delete Chat of Dec 19, 2026, 4:03\u{a0}PM?");
        let costs = support::words(&window, Region::Costs).unwrap();
        let goes = "Everything said in it goes, and what its sub-agents did. The analyses that were saved from it stay.";
        // This service gives no way to its context, so nothing is said of where it is.
        let last = "Something last happened in it on Dec 19, 2026, 4:03\u{a0}PM.";
        assert_eq!(costs, format!("{last} {goes}"));
        in_view(&window, &confirm);
        go_to(&mut window, &confirm);
        press(&mut window, Key::Enter);
        assert!(support::state(&window).dialog().is_none(), "{size:?}");
        let at = support::state(&window).location();
        assert_eq!(at, Location::Sessions(context), "{size:?}");
    }
}

/// What can be done with a chat stands beside its name, in the same order at every width, and what can't be done now says why.
#[test]
fn a_chat_s_actions_stand_beside_its_name_and_say_why_one_cant_be_done() {
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let case = format!("{size:?}, {text:?}");
            let mut window = chatting(size, text);
            let (shown, menu) = support::actions(&window);
            let own = [
                InView::Citations,
                InView::Answers,
                InView::Rename,
                InView::Delete,
            ]
            .map(Id::View);
            assert_eq!(shown[..], own[..shown.len()], "{case}");
            assert_eq!(shown.len() + menu.len(), own.len(), "{case}");
            let page = window.app().page();
            let why = |id: &Id, word: &str| {
                let hidden = menu.iter().find(|it| it.0 == word);
                let own = page.find(id).map(|it| it.refused);
                own.unwrap_or_else(|| hidden.unwrap().1.clone())
            };
            let none = "Nothing here cites a source yet.";
            assert_eq!(why(&own[0], "Citations").as_deref(), Some(none), "{case}");
            assert_eq!(why(&own[1], "Answers"), None, "{case}");
            assert_eq!(why(&own[2], "Rename"), None, "{case}");
            assert_eq!(why(&own[3], "Delete"), None, "{case}");
            drop(page);
            let head = Id::View(InView::Top);
            assert!(support::extent(&window, &head).right > 0.0, "{case}");
            support::act(&mut window, &own[3], "Delete");
            let subject = support::words(&window, Region::Subject).unwrap();
            assert_eq!(
                subject, "Delete Chat of Dec 19, 2026, 4:03\u{a0}PM?",
                "{case}"
            );
        }
    }
}

/// A press on Delete deletes nothing: it asks, and what it asks about is the chat that it began on. Where another shows by the
/// time that it ends, it asks nothing.
#[test]
fn a_press_on_delete_only_asks_and_never_about_a_chat_that_came_under_it() {
    for size in SIZES {
        let mut window = chatting(size, TextSize::default());
        let delete = Id::View(InView::Delete);
        let at = support::whole(&window, &delete).center();
        window.click(at);
        rest(&mut window);
        assert!(support::state(&window).dialog().is_some(), "{size:?}");
        assert_eq!(service(&mut window).deleted, []);
        window.app_mut().app.ask(Command::Close);
        rest(&mut window);
        support::let_click_pass(&mut window);

        window.button(at, false, true);
        window.frame();
        let other = Location::Session {
            context: SHARE.parse().unwrap(),
            session: numbered(77).parse().unwrap(),
            agent: None,
        };
        window.app_mut().app.ask(Command::Open(other.clone()));
        window.frame();
        window.frame();
        assert_eq!(support::state(&window).location(), other);
        assert_eq!(support::whole(&window, &delete).center(), at, "{size:?}");
        window.button(at, false, false);
        rest(&mut window);
        assert!(support::state(&window).dialog().is_none(), "{size:?}");
        assert_eq!(service(&mut window).deleted, []);
    }
}

/// Where a person presses to delete what shows: the bar's own button, or in the menu, which they open first. In a low window
/// either may have to be brought into view.
fn delete_at<S: support::Service>(window: &mut support::Shown<S>, delete: &Id) -> Point {
    if support::actions(window).0.contains(delete) {
        go_to(window, delete);
        return support::whole(window, delete).center();
    }
    go_to(window, &Id::More);
    window.click(support::whole(window, &Id::More).center());
    rest(window);
    support::let_click_pass(window);
    // It is the last of them, which a low window may not show at first.
    press(window, Key::End);
    support::text_with(window, "Delete").unwrap().rect.center()
}

/// Clicks twice at the place of Delete, and after that once at the question's own. `is_under` says that the question's own Delete has
/// come there by the second click.
///
/// A click draws a frame as the button goes down and one as it goes up, and the question shows in the latter. So the second click is in the
/// frame right after that, or eleven frames later.
fn click_delete_twice<S: support::Service>(
    open: impl Fn() -> support::Shown<S>,
    delete: &Id,
    deleted: impl Fn(&mut support::Shown<S>) -> usize,
    (case, is_under): (&str, bool),
) {
    let confirm = Id::Dialog(InDialog::Confirm);
    for later in [1, 12] {
        let mut window = open();
        let at = delete_at(&mut window, delete);
        window.click(at);
        for _ in 1..later {
            window.frame();
        }
        let own = window.app().extent(&confirm);
        let own = own.unwrap_or_else(|| panic!("{case}: it doesn't ask"));
        assert!(!is_under || own.contains(at), "{case}: {own:?}, {at:?}");
        window.click(at);
        rest(&mut window);
        let count = deleted(&mut window);
        assert_eq!(count, 0, "{case}, {later} frames on");
        // One click of its own there is meant, once the time of a double click has passed.
        support::let_click_pass(&mut window);
        support::in_view(&window, &confirm);
        window.click(support::extent(&window, &confirm).center());
        rest(&mut window);
        let count = deleted(&mut window);
        assert_eq!(count, 1, "{case}: a click of its own");
    }
}

/// A double click on Delete deletes nothing: not a chat, a context or an item, not from the menu either, and not where the
/// question's own Delete comes to lie under the pointer, as it does in the last window of each.
#[test]
fn a_double_click_on_delete_only_asks() {
    let context = format!("/contexts/{}", organize::numbered(organize::PSYOPS));
    let item = format!("{context}/items/{}", organize::numbered(organize::ITEM));
    let own = Id::View(InView::Begin(Task::DeleteContext));
    let delete = Id::View(InView::Delete);
    let texts = [TextSize::default(), largest()];
    let windows = SIZES.map(|size| texts.map(|text| (size, text, false)));
    let windows = |last| windows.into_iter().flatten().chain([last]);

    // In the last one Delete is in the menu, and the question's own stands where the menu had it. So it is from 465 high to 510.
    for (size, text, is_under) in windows(((440.0, 490.0), largest(), true)) {
        let case = format!("a chat at {size:?}, {text:?}");
        let count = |window: &mut Shown| service(window).deleted.len();
        let open = || chatting(size, text);
        click_delete_twice(open, &delete, count, (&case, is_under));
    }
    let regular = TextSize::default();
    let others = [
        ("a context", context, own, ((390.0, 358.0), regular, true)),
        ("an item", item, delete, ((390.0, 298.0), regular, true)),
    ];
    for (what, path, delete, last) in others {
        for (size, text, is_under) in windows(last) {
            let case = format!("{what} at {size:?}, {text:?}");
            let count = |window: &mut organize::Shown| {
                let service = &window.app_mut().app.feed_mut().answer;
                service.deleted
            };
            let open = || organize::opened(&path, size, text);
            click_delete_twice(open, &delete, count, (&case, is_under));
        }
    }
}

/// The menu that was opened over one chat isn't there for the next, and a press where its Delete was asks nothing.
///
/// An open menu stands as it opened, so one that outlived its chat would ask about the next where a person saw the first. Two things
/// close it, each by itself: the focus leaves the button, as another chat is another view, and what stays on a button of another
/// view lands there anew. With both out this fails, and with either alone it doesn't.
#[test]
fn the_menu_of_a_chat_closes_as_another_comes_under_it() {
    let mut window = chatting(SIZES[1], largest());
    let delete = Id::View(InView::Delete);
    assert!(
        !support::actions(&window).0.contains(&delete),
        "in the menu"
    );
    let at = delete_at(&mut window, &delete);
    let other = Location::Session {
        context: SHARE.parse().unwrap(),
        session: numbered(77).parse().unwrap(),
        agent: None,
    };
    window.app_mut().app.ask(Command::Open(other.clone()));
    rest(&mut window);
    assert_eq!(support::state(&window).location(), other);
    assert!(support::text_with(&window, "Delete").is_none(), "it closed");
    window.click(at);
    rest(&mut window);
    assert!(support::state(&window).dialog().is_none());
    assert_eq!(service(&mut window).deleted, []);
}

/// The origin of an analysis, with these over what all have.
fn origin(own: Value) -> Value {
    let cited: Value = serde_json::from_str(&occurrence(PDF, "extraction")).unwrap();
    let mut origin = json!({
        "context_id": SHARE,
        "session_id": SESSION,
        "model": "a-model",
        "citations": [{"handle": "h1", "occurrences": [cited]}],
    });
    for (name, value) in own.as_object().unwrap() {
        origin[name] = value.clone();
    }
    origin
}

fn analysis(own: Value, has_lost: bool, size: (f32, f32), text: TextSize) -> Shown {
    let mut window = at(&format!("items/{PDF}"), size, text, (own, has_lost));
    let listens = window.app().app.state().listens().into_iter();
    let mut listens = listens.filter(|it| matches!(it.source, Source::Content(..)));
    let content = listens.next().unwrap();
    let text = Text::read(
        Kind::Markdown,
        "Kept.".to_owned(),
        Part::Whole,
        None,
        || true,
    );
    let text = Heard::Preview(Preview::Text(text.unwrap()));
    let feed = window.app_mut().app.feed_mut();
    feed.state.hear(&content, text);
    rest(&mut window);
    window
}

/// What a tool is told of the origin, row by row: the words and the links in the page's order.
fn rows(window: &Shown) -> Vec<String> {
    let ids = window.app().app.page().ids().into_iter().map(|(_, id)| id);
    let own = ids.filter(|id| {
        matches!(
            id,
            Id::Region(Region::OriginRow(..)) | Id::View(InView::Origin(_) | InView::Prompt)
        )
    });
    let heard = own.map(|id| support::heard(window, &id).unwrap());
    // A row of words has them as its value.
    heard
        .map(|it| it.label.or(it.value).unwrap().into())
        .collect()
}

const PLACE: &str = "extraction, sha256:";

#[test]
fn each_kind_of_analysis_says_where_it_came_from() {
    let open = |own| analysis(origin(own), false, SIZES[0], TextSize::default());
    let place = |window: &Shown| {
        let place = rows(window).pop().unwrap();
        assert!(place.starts_with(PLACE), "{place}");
        assert!(
            place.ends_with("\u{2026} chunker 1, index 0, bytes 0\u{2013}8"),
            "{place}"
        );
        place
    };
    let mut window = open(json!({
        "turn_seq": 2, "messages": ["One?", "Two?"], "system_prompt": "Be brief.",
    }));
    let expected = [
        "Kind: Saved answer",
        "Context",
        SHARE,
        "Session",
        SESSION,
        "Turn: 2",
        "Model: a-model",
        "Messages: 1. One?",
        "2. Two?",
        "System prompt",
        "Show the system prompt",
        "Citations: 1. h1",
        LONG_NAME,
    ];
    assert_eq!(rows(&window), [&expected[..], &[&place(&window)]].concat());
    assert_eq!(support::words(&window, Region::Origin).unwrap(), "Origin");
    go_to(&mut window, &Id::View(InView::Prompt));
    press(&mut window, Key::Enter);
    let shown = rows(&window);
    assert_eq!(shown[10..12], ["Hide the system prompt", "Be brief."]);

    let window = open(json!({"instruction": "Find it.", "schema": {"type": "object"}}));
    let expected = [
        "Kind: Extraction",
        "Context",
        SHARE,
        "Session",
        SESSION,
        "Model: a-model",
        "Instruction: Find it.",
        "Schema: {\n  \"type\": \"object\"\n}",
        "Citations: 1. h1",
        LONG_NAME,
    ];
    assert_eq!(rows(&window), [&expected[..], &[&place(&window)]].concat());

    let bound = json!({
        "target_context_id": TOUR, "instruction": "Survey.", "system_prompt": "p",
        "subagent_session_id": AGENT, "continues": numbered(9), "citations": [],
        "approval": {"decision_id": numbered(8), "decided_at": "2026-12-19T16:01:00Z", "request_id": "r-1"},
    });
    let window = open(bound.clone());
    let approved = format!(
        "Approval: Approved Dec 19, 2026, 4:01\u{a0}PM, decision {}, request r-1",
        numbered(8)
    );
    let expected = [
        "Kind: Bound analysis",
        "Context",
        SHARE,
        "Target context",
        TOUR,
        "Session",
        SESSION,
        "Sub-agent session",
        AGENT,
        "Model: a-model",
        "Instruction: Survey.",
        "System prompt",
        "Show the system prompt",
        &approved,
        "Continues",
        LONG_NAME,
        "Citations: None.",
    ];
    assert_eq!(rows(&window), expected);
    let mut allowed = bound;
    allowed["approval"] = Value::Null;
    let said = rows(&open(allowed));
    assert!(said.contains(&"Approval: None: a stored rule allowed the call.".to_owned()));
}

/// What an origin names may have been deleted since, and the link says so before it is followed.
#[test]
fn an_origin_says_what_is_gone_and_one_that_cannot_be_read_says_that() {
    let own = json!({"instruction": "Find it.", "schema": {}});
    let window = analysis(origin(own), true, SIZES[1], TextSize::default());
    let link = |lead| {
        support::heard(&window, &Id::View(InView::Origin(lead)))
            .unwrap()
            .label
            .unwrap()
    };
    assert_eq!(link(Lead::Context), format!("{SHARE} (deleted)"));
    assert_eq!(link(Lead::Cited(0, 0)), format!("{PDF} (deleted)"));
    let window = analysis(json!({"model": 3}), false, SIZES[1], TextSize::default());
    let why = "This client can't read where this analysis came from.";
    assert_eq!(rows(&window), [why]);
    assert!(says(&window, why));
}

/// Every link is reached by Tab, whole and in view, and its label stands beside it or over it.
#[test]
fn every_link_of_an_origin_is_reached_and_in_view() {
    let own = json!({
        "target_context_id": TOUR, "instruction": "Survey ".repeat(60), "system_prompt": "p",
        "subagent_session_id": AGENT, "continues": numbered(9),
    });
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let mut window = analysis(origin(own.clone()), false, size, text);
            let links = window.app().app.state().controls().into_iter();
            let links = links.filter_map(|it| match it {
                Focus::View(at @ (InView::Origin(_) | InView::Prompt)) => Some(Id::View(at)),
                _ => None,
            });
            let links: Vec<Id> = links.collect();
            assert_eq!(links.len(), 7);
            // The state has their order for the keyboard, and the page has it for the eye and a tool.
            let page = window.app().app.page().ids().into_iter().map(|(_, id)| id);
            let page = page.filter(|id| links.contains(id));
            assert_eq!(page.collect::<Vec<_>>(), links);
            for id in links {
                tab_to(&mut window, &id);
                in_view(&window, &id);
            }
        }
    }
}

/// A text that nobody bounds shows so much, and says what is left out.
#[test]
fn a_long_text_shows_its_beginning_and_says_what_is_left_out_and_where_it_is() {
    let long = "\u{e9}".repeat(20_005);
    let own = json!({"turn_seq": 1, "messages": [long], "system_prompt": long});
    let mut window = analysis(origin(own), false, SIZES[0], TextSize::default());
    let said = rows(&window)
        .into_iter()
        .find(|it| it.starts_with("Messages: 1. "));
    let said = said.unwrap();
    assert!(said.ends_with("\u{2026}\n(5 more letters don't show. The session has all of it, for as long as it is kept.)"));
    assert_eq!(said.matches('\u{e9}').count(), 20_000);
    go_to(&mut window, &Id::View(InView::Prompt));
    press(&mut window, Key::Enter);
    let mut cut = rows(&window).into_iter();
    let nowhere = "(5 more letters don't show. This client shows the rest nowhere.)";
    assert!(cut.any(|it| it.ends_with(nowhere)));
    // Laid out it has letters of its own, which count too.
    let own = json!({"instruction": "i", "schema": {"title": long}});
    let window = analysis(origin(own), false, SIZES[0], TextSize::default());
    let mut cut = rows(&window).into_iter();
    let schema = cut.find(|it| it.starts_with("Schema: ")).unwrap();
    let end = "(22 more letters don't show. The session has all of it, for as long as it is kept.)";
    assert!(schema.ends_with(end));
}

/// Another client deletes the analysis, so that its link goes, and the focus to the field for a name.
#[test]
fn an_enter_for_the_link_to_an_analysis_that_goes_saves_the_answer_no_second_time() {
    let mut window = listing(SIZES[0], TextSize::default());
    press(&mut window, Key::Enter);
    tab_to(&mut window, &SAVED(1));
    let feed = window.app_mut().app.feed_mut();
    let mut listens = feed.state.listens().into_iter();
    let listen = listens.find(|it| it.source == Source::Events).unwrap();
    let gone = events::Event {
        id: "e1".to_owned(),
        time: None,
        what: events::Happening::ItemDeleted(numbered(300).parse().unwrap()),
    };
    let gone = Heard::Events(events::Heard::Event(Ok(gone)));
    feed.state.hear(&listen, gone);
    press(&mut window, Key::Enter);
    assert_eq!(window.app().focus(), Some(&NAME(1)));
    assert_eq!(service(&mut window).analyses.len(), 1);
    press(&mut window, Key::Enter);
    assert_eq!(service(&mut window).analyses.len(), 2);
}
