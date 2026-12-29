//! Adding files as a person does it: they are picked in the system's dialog or dropped on the window, looked at, sent, and
//! watched, by the keyboard, and as a tool is told of them.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::organize::{PSYOPS, RECORDS, SHARE, TOUR, context, failed, id, numbered, page};
use crate::support::{
    self, Answers, Shown, go_to, in_view, open_at, press, rest, says, state, tab_to,
};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::uploads::{Doing, Now, Placed, Reached, Sent};
use mikoshi_fixture::contexts::{Context as Kept, Contexts};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Pick, Refusal, Task};
use mikoshi_state::focus::{InDialog, InHeader};
use mikoshi_state::handed::Handed;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Heard, Listen, Request, Source};
use mikoshi_state::settings::TextSize;
use mikoshi_state::state::Start;
use mikoshi_state::uploads::{Stage, UploadId};
use native_contract::{Driver, Mark};
use native_core::error::Error as ServiceError;
use native_interface::aria::Action;
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Dialog, FileList, Files, NoFiles, Point, Refused, Unfit, Wheel};
use std::path::PathBuf;

/// Share with psyops and a query in it, and tour beside it.
fn service(request: &Request) -> Option<Answer> {
    let own = |number: usize, parent: &str, name: &str| Kept::new(&numbered(number), parent, name);
    let root = ContextId::ROOT.to_string();
    let filter = serde_json::json!([{ "field": "route", "op": "eq", "value": "record" }]);
    let query = Kept {
        filter: Some(filter),
        ..own(RECORDS, &numbered(SHARE), "records")
    };
    let contexts = [
        own(SHARE, &root, "share"),
        own(PSYOPS, &numbered(SHARE), "psyops"),
        own(TOUR, &root, "tour"),
        query,
    ];
    let held = Contexts::new(contexts, |number| numbered(100 + number));
    Some(match request {
        Request::Path(id) => {
            let way = held.path(&id.to_string()).map_err(failed);
            Answer::Path(way.map(|way| {
                let way: Vec<_> = way.iter().map(context).collect();
                Path::try_from(way).unwrap()
            }))
        }
        Request::Children(_, parent, _) => {
            let below = held.children(&parent.to_string()).map_err(failed);
            Answer::Children(below.map(|it| page(it.iter().map(context).map(Ok).collect())))
        }
        Request::Covered(..) => Answer::Covered(Ok(Covered {
            page: page(Vec::new()),
            below: Vec::new(),
        })),
        Request::Note(..) => Answer::Note(Ok(())),
        _ => return None,
    })
}

fn opened(number: usize, size: (f32, f32), text: TextSize, is_read_only: bool) -> Shown {
    let start = Start {
        is_read_only,
        ..support::start(Location::Context(id(number)), text)
    };
    open_at(start, service as Answers, size)
}

/// Uses a control of the dialog, by a key.
fn enter(window: &mut Shown, to: InDialog) {
    go_to(window, &Id::Dialog(to));
    press(window, Key::Enter);
}

fn at(number: usize) -> Shown {
    opened(number, (1280.0, 720.0), TextSize::default(), false)
}

/// A path that is whole on every system.
fn path(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

fn list(names: &[&str]) -> FileList {
    FileList::new(names.iter().map(|it| Ok(path(it)))).unwrap()
}

fn drop_on(window: &mut Shown, files: Result<FileList, NoFiles>) {
    window.files(Files::Dropped { files, at: None });
    rest(window);
}

fn names(window: &Shown) -> Vec<(String, ContextId)> {
    let uploads = state(window).uploads().iter();
    uploads
        .map(|it| (it.name().to_owned(), it.context()))
        .collect()
}

/// A person opens Upload by its key, asks for files, and picks two in the system's dialog, which go at once where they said.
#[test]
fn picked_files_go_at_once_where_the_dialog_says() {
    let mut window = at(PSYOPS);
    press(&mut window, Key::Char('u'));
    let subject = support::words(&window, Region::Subject);
    assert_eq!(subject.as_deref(), Some("Into share/psyops"));
    assert_eq!(support::words(&window, Region::Tally), None);
    enter(&mut window, InDialog::Choose);
    assert_eq!(
        window.picks(),
        [Some(Dialog::files("Choose files to upload"))]
    );
    assert_eq!(names(&window), []);
    // Asked again while the system's dialog is open, it says so, and opens no other.
    enter(&mut window, InDialog::Choose);
    assert_eq!(window.picks(), []);
    assert!(says(&window, "is open already"));

    window.answer(0, Ok(list(&["one.pdf", "two.pdf"])));
    rest(&mut window);
    let into = id(PSYOPS);
    let expected = [("one.pdf".to_owned(), into), ("two.pdf".to_owned(), into)];
    assert_eq!(names(&window), expected);
    let one = Region::Upload(state(&window).uploads()[0].id());
    let said = support::words(&window, one);
    assert_eq!(said.as_deref(), Some("one.pdf: Starting\u{2026}"));
    assert_eq!(
        support::words(&window, Region::Tally).as_deref(),
        Some("2 under way")
    );
}

/// The system's dialog may stay open after the person has changed what is behind it, and what it answers then is no
/// longer what they saw.
#[test]
fn what_is_picked_for_what_has_changed_since_goes_nowhere() {
    let mut window = at(PSYOPS);
    press(&mut window, Key::Char('u'));
    enter(&mut window, InDialog::Choose);
    let _ = window.picks();
    window.app_mut().app.ask(Command::ChooseTarget(id(TOUR)));
    rest(&mut window);
    window.answer(0, Ok(list(&["one.pdf"])));
    rest(&mut window);
    assert_eq!(names(&window), []);
    assert!(says(&window, "one.pdf"));

    enter(&mut window, InDialog::Choose);
    let _ = window.picks();
    press(&mut window, Key::Escape);
    assert!(state(&window).dialog().is_none());
    assert_eq!(window.picks(), [None], "the ask is taken back");
    window.answer(1, Ok(list(&["two.pdf"])));
    rest(&mut window);
    assert_eq!(names(&window), []);
    assert!(state(&window).dialog().is_none());

    // The next ask is another.
    press(&mut window, Key::Char('u'));
    enter(&mut window, InDialog::Choose);
    assert_eq!(window.picks().len(), 1);
    window.answer(2, Err(NoFiles::Cancelled));
    rest(&mut window);
    assert_eq!(names(&window), []);
    enter(&mut window, InDialog::Choose);
    assert_eq!(window.picks().len(), 1, "it asks anew after a no");
}

/// The dialog that asked may be closed and another opened before a frame has shown it. What is picked for the first is for
/// nobody then, and what is picked for the second goes where that says.
#[test]
fn an_ask_goes_with_its_dialog_though_another_opens_within_the_frame() {
    let mut window = at(PSYOPS);
    press(&mut window, Key::Char('u'));
    enter(&mut window, InDialog::Choose);
    assert_eq!(window.picks().len(), 1);
    let ask = Command::Pick(Pick::Files(id(PSYOPS)));
    for command in [Command::Close, Command::Begin(Task::Upload), ask] {
        window.app_mut().app.ask(command);
    }
    rest(&mut window);
    assert_eq!(
        window.picks(),
        [Some(Dialog::files("Choose files to upload"))]
    );
    assert!(!says(&window, "is open already"));
    window.answer(0, Ok(list(&["one.pdf"])));
    rest(&mut window);
    assert_eq!(names(&window), []);
    assert!(!says(&window, "one.pdf"));
    window.answer(1, Ok(list(&["two.pdf"])));
    rest(&mut window);
    assert_eq!(names(&window), [("two.pdf".to_owned(), id(PSYOPS))]);
}

/// A drop waits so that a person sees the names, so it brings them into view wherever the dialog was scrolled, in a window
/// that is small and low too: what isn't taken, and the first file that is new. The focus stays where it is, and a tool is
/// told how many came and where they'd go.
#[test]
fn a_drop_brings_what_came_into_view_and_leaves_the_focus() {
    let largest = *TextSize::ALL.last().unwrap();
    let shows = |window: &Shown, region: Region| window.app().whole(&Id::Region(region)).is_some();
    let listed = |window: &Shown, at: usize| state(window).files_listed().unwrap().files()[at].id();
    for size in [(390.0, 844.0), (390.0, 500.0)] {
        let mut window = opened(PSYOPS, size, largest, false);
        press(&mut window, Key::Char('u'));
        let focus = window.app().focus().cloned();
        press(&mut window, Key::Escape);

        let first = ["1", "2", "3", "4", "5", "6"].map(|it| format!("recording {it}.wav"));
        drop_on(&mut window, Ok(list(&first.each_ref().map(String::as_str))));
        assert_eq!(window.app().focus().cloned(), focus, "{size:?}");
        let waiting = Region::Waiting(listed(&window, 0));
        assert!(shows(&window, waiting), "{size:?}: the first name");
        let said = support::words(&window, Region::Listing);
        let expected = "6 files listed for share/psyops, and not uploaded yet.";
        assert_eq!(said.as_deref(), Some(expected));
        for _ in 0..4 {
            rest(&mut window);
        }
        assert!(shows(&window, waiting), "{size:?}: it stays");

        let folder = Refused {
            name: path("a folder").to_string_lossy().into_owned(),
            why: Unfit::Folder,
        };
        let more = FileList::new([Ok(path("seven.pdf")), Err(folder)]).unwrap();
        drop_on(&mut window, Ok(more));
        assert_eq!(window.app().focus().cloned(), focus, "{size:?}");
        assert!(
            shows(&window, Region::NotTaken),
            "{size:?}: what isn't taken"
        );
        drop_on(&mut window, Ok(list(&["eight.pdf"])));
        let eight = Region::Waiting(listed(&window, 7));
        assert!(shows(&window, eight), "{size:?}: the new one, far down");

        // It is brought once: a person who scrolls away stays there.
        let body = support::whole(&window, &Id::Region(Region::Body));
        window.point(body.center());
        window.wheel(Wheel {
            points: 4000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        assert!(!shows(&window, eight), "{size:?}: scrolled away");
    }
}

/// The rows of uploads that begin come into view as their button is pressed, and stay put after that.
#[test]
fn the_uploads_that_a_press_begins_come_into_view() {
    let largest = *TextSize::ALL.last().unwrap();
    for size in [(390.0, 844.0), (390.0, 620.0), (1280.0, 720.0)] {
        let mut window = opened(PSYOPS, size, largest, false);
        drop_on(&mut window, Ok(list(&["one.pdf", "two.pdf"])));
        // From the top, where the tree of targets is.
        let body = support::whole(&window, &Id::Region(Region::Body));
        window.point(body.center());
        window.wheel(Wheel {
            points: 4000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let confirm = support::whole(&window, &Id::Dialog(InDialog::Confirm));
        window.click(confirm.center());
        rest(&mut window);
        let uploads = state(&window).uploads();
        let last = Id::Region(Region::Upload(uploads.last().unwrap().id()));
        assert_eq!(uploads.len(), 2);
        support::in_view(&window, &last);
        assert_eq!(
            window.app().focus(),
            Some(&Id::Dialog(InDialog::Confirm)),
            "{size:?}"
        );
        let body = support::whole(&window, &Id::Region(Region::Body));
        window.point(body.center());
        window.wheel(Wheel {
            points: 4000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        assert!(window.app().whole(&last).is_none(), "{size:?}: it is held");
    }
}

/// A finger that only rests on the dialog holds it still, and they are seen once it lifts, and not again.
#[test]
fn what_a_drop_brought_under_a_finger_comes_into_view_as_it_lifts() {
    let largest = *TextSize::ALL.last().unwrap();
    let mut window = opened(PSYOPS, (390.0, 500.0), largest, false);
    let first = ["1", "2", "3", "4", "5", "6"].map(|it| format!("recording {it}.wav"));
    drop_on(&mut window, Ok(list(&first.each_ref().map(String::as_str))));
    let body = support::whole(&window, &Id::Region(Region::Body));
    // Beside all that a tap would press.
    let bare = Point::new(body.left + 2.0, body.center().y);
    window.finger(bare, true);
    window.frame();
    drop_on(&mut window, Ok(list(&["seven.pdf"])));
    let seven = state(&window).files_listed().unwrap().files()[6].id();
    let seven = Id::Region(Region::Waiting(seven));
    assert!(window.app().whole(&seven).is_none(), "it is held");
    window.finger(bare, false);
    rest(&mut window);
    assert!(window.app().whole(&seven).is_some(), "it lifts");
    window.point(body.center());
    window.wheel(Wheel {
        points: 4000.0,
        ..Wheel::default()
    });
    rest(&mut window);
    assert!(window.app().whole(&seven).is_none(), "scrolled away");
}

/// While files are over the window it says what a drop does with them, and why where nothing takes them. A system can end a
/// drag without a word, so the person's next key or move of the pointer ends that too.
#[test]
fn files_over_the_window_are_told_what_a_drop_does() {
    const HERE: &str = "Drop here.";
    const NOT: &str = "Files can't be dropped here now.";
    let over = |window: &mut Shown| {
        window.files(Files::Over(None));
        rest(window);
    };
    let mut window = at(PSYOPS);
    assert!(!says(&window, HERE));
    over(&mut window);
    assert!(says(&window, HERE));
    let told = support::words(&window, Region::Over).unwrap();
    assert!(told.starts_with(HERE), "{told}");
    assert!(state(&window).dialog().is_none(), "nothing is taken yet");
    window.files(Files::Left);
    rest(&mut window);
    assert!(!says(&window, HERE));
    over(&mut window);
    press(&mut window, Key::Down);
    assert!(!says(&window, HERE), "a key");
    over(&mut window);
    window.point(Point::new(40.0, 40.0));
    rest(&mut window);
    assert!(!says(&window, HERE), "the pointer");
    over(&mut window);
    window.wheel(Wheel {
        lines: -1.0,
        ..Wheel::default()
    });
    rest(&mut window);
    assert!(!says(&window, HERE), "its wheel");
    over(&mut window);
    let button = Id::Header(InHeader::Upload);
    window.ask(Action::Focus, node_id(&button));
    rest(&mut window);
    assert!(!says(&window, HERE), "a tool");
    over(&mut window);
    drop_on(&mut window, Ok(list(&["one.pdf"])));
    assert!(!says(&window, HERE) && says(&window, "one.pdf"));

    press(&mut window, Key::Escape);
    window.app_mut().app.ask(Command::ShowHelp);
    over(&mut window);
    assert!(!says(&window, HERE) && says(&window, NOT));
    let told = support::words(&window, Region::Over).unwrap();
    assert!(told.ends_with(&Refusal::Covered.to_string()), "{told}");
    let mut window = opened(PSYOPS, (1280.0, 720.0), TextSize::default(), true);
    over(&mut window);
    assert!(says(&window, NOT));
}

/// Uploads go on once the dialog is closed, and the button in the header says how many, to the eye and to a tool.
#[test]
fn uploads_go_on_when_the_dialog_closes_and_the_header_counts_them() {
    let mut window = at(PSYOPS);
    let button = Id::Header(InHeader::Upload);
    let counted = |window: &Shown| {
        let own = support::whole(window, &button);
        let mut marks = window.app().marks().iter();
        marks.find_map(|mark| match mark {
            Mark::Text(it) if own.inset(-8.0, -8.0).contains(it.rect.center()) => {
                it.text.parse::<usize>().ok()
            }
            _ => None,
        })
    };
    assert_eq!(counted(&window), None);
    let [half, ..] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    press(&mut window, Key::Escape);
    assert!(state(&window).dialog().is_none());
    assert_eq!(counted(&window), Some(1), "one failed and one is there");
    assert_eq!(
        support::heard(&window, &button).unwrap().label.unwrap(),
        "Upload, 1 under way"
    );
    let now = Now {
        length: 4_000_000,
        reached: Reached::Nothing,
        kept: Some(1_000_000),
        doing: Doing::Sending(2_000_000),
    };
    hear(&mut window, 0, Heard::Upload(now));
    rest(&mut window);
    press(&mut window, Key::Char('u'));
    let said = support::words(&window, Region::Upload(half)).unwrap();
    assert!(said.starts_with("half.pdf: Sending, 50%"), "{said}");
}

/// On a phone with the largest letters that button is in the menu, and the menu's own says it.
#[test]
fn the_headers_menu_says_what_goes_on_in_it() {
    let largest = *TextSize::ALL.last().unwrap();
    let mut window = opened(PSYOPS, (390.0, 844.0), largest, false);
    let hears = |window: &Shown| {
        let own = support::heard(window, &Id::HeaderMenu).unwrap();
        assert_eq!(
            own.label.as_deref(),
            Some("More of the app"),
            "its name stays"
        );
        own.description
    };
    assert_eq!(hears(&window), None);
    sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    press(&mut window, Key::Escape);
    assert_eq!(hears(&window).as_deref(), Some("Upload, 1 under way"));
}

/// Of 250 files a hundred show, and the last, and beside the button stands how many names a person hasn't seen.
#[test]
fn a_long_list_says_how_many_names_do_not_show_and_shows_the_last() {
    let mut window = at(PSYOPS);
    let names: Vec<String> = (1..=250).map(|it| format!("tape {it}.wav")).collect();
    drop_on(
        &mut window,
        Ok(list(&names.iter().map(String::as_str).collect::<Vec<_>>())),
    );
    let into = support::words(&window, Region::Chosen).unwrap();
    assert_eq!(into, "Into share/psyops. 149 names don't show.");
    assert!(says(&window, "149 names don't show"));
    let last = state(&window).files_listed().unwrap().files()[249].id();
    enter(&mut window, InDialog::MoreFiles);
    let into = support::words(&window, Region::Chosen).unwrap();
    assert_eq!(into, "Into share/psyops. 49 names don't show.");
    enter(&mut window, InDialog::LeaveOut(last));
    let into = support::words(&window, Region::Chosen).unwrap();
    assert_eq!(into, "Into share/psyops. 48 names don't show.");
}

/// Files dropped on the page open the dialog where they would go. A person takes one off, by the keyboard, and sends the rest.
#[test]
fn dropped_files_are_looked_at_and_sent_by_the_keyboard() {
    let mut window = at(PSYOPS);
    let folder = Refused {
        name: path("a folder").to_string_lossy().into_owned(),
        why: Unfit::Folder,
    };
    let files = ["one.pdf", "two.pdf", "three.pdf"].map(|it| Ok(path(it)));
    let files = FileList::new(files.into_iter().chain([Err(folder)])).unwrap();
    drop_on(&mut window, Ok(files));
    assert!(state(&window).files_listed().is_some());
    assert_eq!(names(&window), []);
    for name in ["one.pdf", "two.pdf", "three.pdf"] {
        assert!(says(&window, name), "{name} is drawn");
    }
    let refused = support::words(&window, Region::NotTaken);
    let expected = "Not taken:\na folder: It is a folder.";
    assert_eq!(refused.as_deref(), Some(expected));
    let confirm = Id::Dialog(InDialog::Confirm);
    let label = |window: &Shown| support::heard(window, &confirm).and_then(|it| it.label);
    assert_eq!(label(&window).as_deref(), Some("Upload 3 files"));
    let into = support::words(&window, Region::Chosen);
    assert_eq!(into.as_deref(), Some("Into share/psyops"));

    let two = state(&window).files_listed().unwrap().files()[1].id();
    let leave_out = InDialog::LeaveOut(two);
    let named = support::heard(&window, &Id::Dialog(leave_out.clone()))
        .unwrap()
        .label
        .unwrap();
    assert_eq!(named, "Leave out two.pdf");
    enter(&mut window, leave_out);
    assert!(!says(&window, "two.pdf"));
    let three = state(&window).files_listed().unwrap().files()[1].id();
    let next = Id::Dialog(InDialog::LeaveOut(three));
    assert_eq!(
        window.app().focus(),
        Some(&next),
        "it goes on down the list"
    );
    // All the way by Tab, once: nothing between a person and what sends takes the key.
    tab_to(&mut window, &confirm);
    press(&mut window, Key::Enter);
    let sent: Vec<String> = names(&window).into_iter().map(|it| it.0).collect();
    assert_eq!(sent, ["one.pdf", "three.pdf"]);
    // It stays there, and so does the focus, for a second press to do nothing.
    assert_eq!(label(&window).as_deref(), Some("Upload files"));
    assert_eq!(window.app().focus(), Some(&confirm));
    press(&mut window, Key::Enter);
    assert_eq!(state(&window).uploads().len(), 2);
}

/// Who presses twice where they meant once does nothing the second time: what sent the files stays beneath the pointer,
/// however much higher the rows of uploads are than those of files.
#[test]
fn a_second_press_on_upload_lands_on_the_same_button() {
    let largest = *TextSize::ALL.last().unwrap();
    for size in [(1280.0, 720.0), (1280.0, 1200.0), (390.0, 844.0)] {
        for text in [TextSize::default(), largest] {
            for count in [1, 3, 12] {
                let mut window = opened(PSYOPS, size, text, false);
                let names: Vec<String> = (0..count).map(|it| format!("tape {it}.wav")).collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                drop_on(&mut window, Ok(list(&names)));
                let confirm = Id::Dialog(InDialog::Confirm);
                let own = support::whole(&window, &confirm);
                for _ in 0..2 {
                    window.click(own.center());
                    rest(&mut window);
                    let now = support::whole(&window, &confirm);
                    let told = format!("{size:?}, {text:?}, {count}: {own:?}, {now:?}");
                    assert!(now.contains(own.center()), "{told}");
                    assert_eq!(state(&window).uploads().len(), count, "{told}");
                    let mut stages = state(&window).uploads().iter();
                    assert!(stages.all(|it| *it.stage() != Stage::Cancelling), "{told}");
                }
                let sheet = window.app().whole(&Id::Region(Region::Dialog));
                assert!(sheet.is_some(), "{size:?}, {text:?}, {count}: it is cut");
            }
        }
    }
}

/// Who asks for more names goes on from the first of them, in view.
#[test]
fn more_names_are_gone_on_with_from_the_first() {
    let mut window = at(PSYOPS);
    let names: Vec<String> = (0..250).map(|it| format!("tape {it}.wav")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    drop_on(&mut window, Ok(list(&names)));
    enter(&mut window, InDialog::MoreFiles);
    let first = state(&window).files_listed().unwrap().files()[100].id();
    let own = Id::Dialog(InDialog::LeaveOut(first));
    assert_eq!(window.app().focus(), Some(&own));
    support::whole(&window, &Id::Region(Region::Waiting(first)));
    assert!(says(&window, "tape 100.wav"));
}

/// All of them can be taken away at once, and what a tool is told of the list goes with it.
#[test]
fn the_whole_list_can_be_left_out_and_nothing_is_said_of_it_then() {
    let mut window = at(PSYOPS);
    drop_on(&mut window, Ok(list(&["one.pdf", "two.pdf"])));
    let said = "2 files listed for share/psyops, and not uploaded yet.";
    assert_eq!(
        support::words(&window, Region::Listing).as_deref(),
        Some(said)
    );
    assert!(says(&window, said));
    let announced = window.told(|heard| heard.announced().to_vec());
    assert!(announced.iter().any(|it| it == said), "{announced:?}");
    enter(&mut window, InDialog::LeaveAllOut);
    assert_eq!(support::words(&window, Region::Listing), None);
    window.told(|heard| {
        let mut names = heard.nodes.values().filter_map(|it| it.label.as_deref());
        assert!(!names.any(|it| it.contains("listed for")));
    });
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Choose)));
}

/// Why no files came is said, and a dialog that a person closed says nothing.
#[test]
fn why_no_files_came_is_said_unless_the_person_wanted_none() {
    let mut window = at(PSYOPS);
    drop_on(&mut window, Err(NoFiles::TooMany));
    assert!(says(&window, "More than 1000 files at once."));
    assert!(state(&window).dialog().is_none());
    let mut window = at(PSYOPS);
    press(&mut window, Key::Char('u'));
    let quiet = window.app().marks().len();
    enter(&mut window, InDialog::Choose);
    let _ = window.picks();
    window.answer(0, Err(NoFiles::Cancelled));
    rest(&mut window);
    assert_eq!(window.app().marks().len(), quiet, "nothing more is drawn");
    // Whatever the answer, the ask has had it.
    let waits = |window: &Shown| {
        let nothing = Handed::picked(Vec::new(), Vec::new());
        state(window).check(&Command::Take(nothing)).is_ok()
    };
    assert!(!waits(&window));
    enter(&mut window, InDialog::Choose);
    assert!(waits(&window));
    window.answer(1, Err(NoFiles::NoPicker("Install one".to_owned())));
    rest(&mut window);
    assert!(!waits(&window));
    // It stands where files are asked for and covers nothing, until the person asks again.
    let said = "This system has no dialog for files. Install one. Files can still be dropped here.";
    assert_eq!(
        support::words(&window, Region::NoFiles).as_deref(),
        Some(said)
    );
    let own = support::whole(&window, &Id::Region(Region::NoFiles));
    let choose = support::whole(&window, &Id::Dialog(InDialog::Choose));
    assert!(own.top >= choose.bottom, "{own:?}, {choose:?}");
    let times = window.told(|heard| {
        let names = heard.nodes.values().filter_map(|it| it.label.as_deref());
        names.filter(|it| it.contains("Install one")).count()
    });
    assert_eq!(times, 1, "it is said there alone");
    let marks = window.app().marks().len();
    press(&mut window, Key::Escape);
    assert!(state(&window).dialog().is_none(), "nothing stood over it");
    assert!(window.app().marks().len() < marks);
}

/// In a small window too, where the button is and what is under it isn't.
#[test]
fn why_no_files_came_is_brought_into_view() {
    let largest = *TextSize::ALL.last().unwrap();
    let mut window = opened(PSYOPS, (390.0, 500.0), largest, false);
    press(&mut window, Key::Char('u'));
    enter(&mut window, InDialog::Choose);
    let why = "Install one".to_owned();
    window.answer(0, Err(NoFiles::NoPicker(why)));
    rest(&mut window);
    let own = window.app().whole(&Id::Region(Region::NoFiles));
    assert!(own.is_some());
}

/// Files that aren't taken say why where a person looks: what is open over the page, or that the client only reads.
#[test]
fn a_drop_that_nothing_takes_says_why() {
    let mut window = at(PSYOPS);
    window.app_mut().app.ask(Command::ShowHelp);
    rest(&mut window);
    drop_on(&mut window, Ok(list(&["one.pdf"])));
    assert!(says(&window, &Refusal::Covered.to_string()));
    let mut window = opened(PSYOPS, (1280.0, 720.0), TextSize::default(), true);
    drop_on(&mut window, Ok(list(&["one.pdf"])));
    assert!(state(&window).dialog().is_none());
    // The banner says it before, in other words.
    assert!(says(&window, &Refusal::ReadOnly.to_string()));
}

/// A query context takes no files: the button is refused, and what says why stands with it.
#[test]
fn a_target_that_takes_no_files_says_why() {
    let mut window = at(PSYOPS);
    press(&mut window, Key::Char('u'));
    window.app_mut().app.ask(Command::ChooseTarget(id(RECORDS)));
    rest(&mut window);
    let subject = support::words(&window, Region::Subject);
    assert_eq!(subject.as_deref(), Some("Into share/records"));
    let why = Refusal::HoldsNoFiles.to_string();
    assert!(says(&window, &why));
    let about = support::heard(&window, &Id::Dialog(InDialog::Choose))
        .unwrap()
        .description;
    assert!(about.is_some_and(|it| it.contains(&why)));
    enter(&mut window, InDialog::Choose);
    assert_eq!(window.picks(), []);
}

fn listens(window: &Shown, number: usize) -> Listen {
    let own = state(window).uploads()[number].id();
    let is_it = |it: &Listen| matches!(&it.source, Source::Upload(id, _) if *id == own);
    state(window).listens().into_iter().find(is_it).unwrap()
}

fn hear(window: &mut Shown, number: usize, heard: Heard) {
    let listen = listens(window, number);
    window.app_mut().app.feed_mut().state.hear(&listen, heard);
}

fn gone() -> Error {
    ServiceError::Network("the connection was lost".to_owned()).into()
}

/// Three files into psyops: one half sent, one that failed, and one there.
fn sending(window: &mut Shown, names: &[&str; 3]) -> [UploadId; 3] {
    press(window, Key::Char('u'));
    let files = names.map(path).to_vec();
    let listed = Handed::dropped(files.clone(), Vec::new());
    window.app_mut().app.ask(Command::Take(listed));
    window.app_mut().app.ask(Command::Upload(id(PSYOPS), files));
    let now = Now {
        length: 4_000_000,
        reached: Reached::Nothing,
        kept: Some(1_000_000),
        doing: Doing::Sending(1_000_000),
    };
    hear(window, 0, Heard::Upload(now));
    hear(window, 1, Heard::Failed(gone()));
    let item = numbered(77).parse().unwrap();
    let placed = Placed {
        item,
        was_there: true,
    };
    hear(window, 2, Heard::Sent(Sent::Placed(placed)));
    rest(window);
    [0, 1, 2].map(|number| state(window).uploads()[number].id())
}

/// Each row says which file, how far it is, and what can be done with it, to a tool in whole and to the eye in short.
#[test]
fn each_upload_says_how_it_stands_and_what_can_be_done_with_it() {
    let mut window = opened(PSYOPS, (1280.0, 1200.0), TextSize::default(), false);
    let [half, failed, there] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    let said = |id| support::words(&window, Region::Upload(id)).unwrap();
    assert_eq!(
        said(half),
        "half.pdf: Sending, 25% \u{b7} 1\u{a0}MB of 4\u{a0}MB"
    );
    let why = gone().to_string();
    assert_eq!(said(failed), format!("failed.pdf: Not uploaded. {why}"));
    assert_eq!(said(there), "there.pdf: Already in this context");
    // What went wrong is told by its name, and what goes as it should has no mark.
    let own = |id| support::whole(&window, &Id::Region(Region::Upload(id)));
    let marked = |words| support::painted(&window, words).map(|it| it.center());
    assert!(own(failed).contains(marked("Failed").unwrap()));
    assert_eq!(marked("Uploaded"), None);
    for row in [
        Id::Region(Region::Upload(half)),
        Id::Region(Region::Upload(failed)),
        Id::Dialog(InDialog::Uploaded(there)),
    ] {
        assert_eq!(support::icons_in(&window, &row), 0);
    }
    let tally = support::words(&window, Region::Tally);
    assert_eq!(tally.as_deref(), Some("1 under way, 1 failed, 1 done"));
    for words in ["1\u{a0}MB of 4\u{a0}MB", &why, "Already in this context"] {
        assert!(says(&window, words), "{words} is drawn");
    }
    for (control, name, short) in [
        (InDialog::Pause(half), "Pause half.pdf", "Pause"),
        (InDialog::Cancel(half), "Cancel half.pdf", "Cancel"),
        (
            InDialog::Pause(failed),
            "Try again with failed.pdf",
            "Try again",
        ),
        (InDialog::Cancel(there), "Clear there.pdf", "Clear"),
    ] {
        let control = Id::Dialog(control);
        assert_eq!(
            support::heard(&window, &control).unwrap().label.unwrap(),
            name
        );
        let mut marks = window.app().marks().iter();
        let is_in = |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == short);
        assert!(marks.any(is_in), "{short} is drawn");
        assert!(window.app().whole(&control).is_some(), "{short} shows");
    }
    // What is chosen now is said of what goes elsewhere.
    window.app_mut().app.ask(Command::ChooseTarget(id(TOUR)));
    rest(&mut window);
    let said = support::words(&window, Region::Upload(half)).unwrap();
    assert!(said.ends_with("into share/psyops"), "{said}");
}

/// The service took the file, and its context went meanwhile: the row says so, leads nowhere, and can only be cleared.
#[test]
fn a_file_whose_context_is_gone_is_in_none_and_can_only_be_cleared() {
    let mut window = at(PSYOPS);
    press(&mut window, Key::Char('u'));
    let files = vec![path("lost.pdf"), path("other.pdf")];
    let listed = Handed::dropped(files.clone(), Vec::new());
    window.app_mut().app.ask(Command::Take(listed));
    window.app_mut().app.ask(Command::Upload(id(PSYOPS), files));
    let item = numbered(77).parse().unwrap();
    hear(&mut window, 0, Heard::Sent(Sent::Homeless(item)));
    rest(&mut window);
    let own = state(&window).uploads()[0].id();
    let said = support::words(&window, Region::Upload(own)).unwrap();
    assert!(
        said.starts_with("lost.pdf: It arrived, but its context is gone"),
        "{said}"
    );
    assert!(!said.contains("into "), "{said}");
    let tally = support::words(&window, Region::Tally);
    assert_eq!(tally.as_deref(), Some("1 under way, 1 failed"));
    let is_gone = |control| support::is_gone(&window, &Id::Dialog(control));
    assert!(is_gone(InDialog::Uploaded(own)), "no link");
    assert!(is_gone(InDialog::Pause(own)), "no way to try again");
    let clear = Id::Dialog(InDialog::Cancel(own));
    assert_eq!(
        support::heard(&window, &clear).unwrap().label.unwrap(),
        "Clear lost.pdf"
    );
    enter(&mut window, InDialog::Cancel(own));
    assert_eq!(state(&window).upload(own), None);
}

/// Two of one name keep their folder once they were sent, a finished one says how large it is, and the first is told from the
/// second by its buttons too.
#[test]
fn sent_files_of_one_name_say_their_folders_and_a_finished_one_its_size() {
    let mut window = opened(PSYOPS, (1280.0, 1200.0), TextSize::default(), false);
    sending(&mut window, &["one/a.pdf", "b.pdf", "two/a.pdf"]);
    let ids = [0, 2].map(|number| state(&window).uploads()[number].id());
    for (own, folder) in ids.into_iter().zip(["one", "two"]) {
        let folder = path(folder).to_string_lossy().into_owned();
        assert!(says(&window, &format!("in {folder}")), "{folder} is drawn");
        let named = format!("a.pdf in {folder}");
        let said = support::words(&window, Region::Upload(own)).unwrap();
        assert!(said.starts_with(&named), "{said}");
        let cancel = support::heard(&window, &Id::Dialog(InDialog::Cancel(own)))
            .unwrap()
            .label
            .unwrap();
        assert!(cancel.ends_with(&named), "{cancel}");
    }
    let mut window = at(PSYOPS);
    let [half, ..] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    let item = numbered(78).parse().unwrap();
    let placed = Placed {
        item,
        was_there: false,
    };
    hear(&mut window, 0, Heard::Sent(Sent::Placed(placed)));
    rest(&mut window);
    let said = support::words(&window, Region::Upload(half)).unwrap();
    assert!(said.ends_with("Uploaded \u{b7} 4\u{a0}MB"), "{said}");
}

/// Files don't go to a context that can't be read, which a person hears by the button before they pick any.
#[test]
fn a_target_that_cannot_be_read_takes_no_files() {
    let deaf = |request: &Request| match request {
        Request::Path(it) if *it == id(TOUR) => Some(Answer::Path(Err(gone()))),
        _ => service(request),
    };
    let mut window = opened(PSYOPS, (1280.0, 720.0), TextSize::default(), false);
    window.app_mut().app.feed_mut().answer = deaf;
    press(&mut window, Key::Char('u'));
    window.app_mut().app.ask(Command::ChooseTarget(id(TOUR)));
    rest(&mut window);
    let why = Refusal::Unreadable.to_string();
    assert!(says(&window, &why));
    enter(&mut window, InDialog::Choose);
    assert_eq!(window.picks(), []);
}

/// A person stops an upload, goes on with it, clears one that is there and gives another up, by the keyboard, and the focus
/// stays in the list.
#[test]
fn an_upload_is_paused_gone_on_with_cancelled_and_cleared_by_the_keyboard() {
    let mut window = at(PSYOPS);
    let [half, failed, there] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    enter(&mut window, InDialog::Pause(half));
    let said = support::words(&window, Region::Upload(half)).unwrap();
    assert!(said.starts_with("half.pdf: Paused"), "{said}");
    let own = Id::Dialog(InDialog::Pause(half));
    assert_eq!(
        support::heard(&window, &own).unwrap().label.unwrap(),
        "Go on with half.pdf"
    );
    assert!(says(&window, "Go on"));
    support::let_turn(&mut window);
    press(&mut window, Key::Enter);
    assert!(
        state(&window)
            .upload(half)
            .is_some_and(|it| !it.is_stopped())
    );
    enter(&mut window, InDialog::Pause(failed));
    assert!(
        state(&window)
            .upload(failed)
            .is_some_and(|it| !it.is_stopped())
    );
    enter(&mut window, InDialog::Cancel(there));
    assert_eq!(state(&window).upload(there), None);
    let choose = Id::Dialog(InDialog::Choose);
    assert_eq!(window.app().focus(), Some(&choose));
    enter(&mut window, InDialog::Cancel(half));
    let said = support::words(&window, Region::Upload(half)).unwrap();
    assert!(said.starts_with("half.pdf: Cancelling"), "{said}");
}

/// Where the window is narrow and low, and the text and the names are large, nothing is wider than the dialog, and each control
/// is in view as the focus comes to it.
#[test]
fn long_names_fit_a_small_window_with_the_largest_text() {
    let long = "a very long name of a recording that somebody made one summer ".repeat(3);
    let names = [1, 2, 3].map(|number| format!("{long}{number}.wav"));
    let names = [0, 1, 2].map(|it| names[it].as_str());
    let largest = *TextSize::ALL.last().unwrap();
    for size in [(390.0, 500.0), (390.0, 844.0), (1280.0, 720.0)] {
        let mut window = opened(PSYOPS, size, largest, false);
        let [half, ..] = sending(&mut window, &names);
        drop_on(&mut window, Ok(list(&names)));
        let sheet = window.app().whole(&Id::Region(Region::Dialog));
        let sheet = sheet.unwrap_or_else(|| panic!("{size:?}: it is cut"));
        let named = support::extent(&window, &Id::Region(Region::Upload(half)));
        let told = format!("{size:?}: {named:?} in {sheet:?}");
        assert!(named.width() * 2.0 > sheet.width(), "{told}");
        let mut seen = 0;
        for _ in 0..60 {
            window.tab(false);
            rest(&mut window);
            let focus = window.app().focus().cloned().unwrap();
            let own = support::extent(&window, &focus);
            let told = format!("{size:?}, {focus:?}: {own:?} in {sheet:?}");
            assert!(own.left >= sheet.left && own.right <= sheet.right, "{told}");
            in_view(&window, &focus);
            seen += usize::from(matches!(focus, Id::Dialog(InDialog::LeaveOut(_))));
        }
        assert!(seen >= 3, "{size:?}: every row is come to");
    }
}

/// The key and the button in the header both open it.
#[test]
fn the_header_has_a_way_to_upload() {
    let mut window = at(PSYOPS);
    let own = support::whole(&window, &Id::Header(InHeader::Upload));
    window.click(own.center());
    rest(&mut window);
    assert!(state(&window).files_listed().is_some());
}

/// Pause goes as its file is there, and the focus to what clears the row, which nobody pressed.
#[test]
fn an_enter_for_pause_clears_no_row_as_its_file_arrives() {
    let mut window = at(PSYOPS);
    let [half, ..] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    support::go_to(&mut window, &Id::Dialog(InDialog::Pause(half)));
    let placed = Placed {
        item: numbered(78).parse().unwrap(),
        was_there: false,
    };
    hear(&mut window, 0, Heard::Sent(Sent::Placed(placed)));
    press(&mut window, Key::Enter);
    assert!(state(&window).upload(half).is_some());
    let clear = Id::Dialog(InDialog::Cancel(half));
    assert_eq!(window.app().focus(), Some(&clear));
    support::let_turn(&mut window);
    press(&mut window, Key::Enter);
    assert_eq!(state(&window).upload(half), None);
}

/// Nor does a second Enter at once go on with what the first paused.
#[test]
fn a_second_enter_at_once_leaves_an_upload_paused() {
    for (frames, goes_on) in [(1, false), (10, true)] {
        let mut window = at(PSYOPS);
        let [half, ..] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
        support::go_to(&mut window, &Id::Dialog(InDialog::Pause(half)));
        window.key(Key::Enter, Modifiers::NONE, true);
        window.key(Key::Enter, Modifiers::NONE, false);
        for _ in 0..=frames {
            window.frame();
        }
        window.press(Key::Enter, Modifiers::NONE);
        let is_stopped = state(&window).upload(half).unwrap().is_stopped();
        assert_eq!(is_stopped, !goes_on, "{frames} frames");
    }
}

/// Cancel becomes Clear as the upload ends, by itself.
#[test]
fn an_enter_for_cancel_clears_no_row_as_its_file_arrives() {
    let mut window = at(PSYOPS);
    let [half, ..] = sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
    support::go_to(&mut window, &Id::Dialog(InDialog::Cancel(half)));
    let placed = Placed {
        item: numbered(78).parse().unwrap(),
        was_there: false,
    };
    hear(&mut window, 0, Heard::Sent(Sent::Placed(placed)));
    // It has shown for two frames.
    window.frame();
    press(&mut window, Key::Enter);
    assert!(state(&window).upload(half).is_some());
    support::let_turn(&mut window);
    press(&mut window, Key::Enter);
    assert_eq!(state(&window).upload(half), None);
}

/// Pause becomes "Try again" as the upload fails.
#[test]
fn a_press_on_pause_tries_nothing_again() {
    let half = |window: &Shown| state(window).uploads()[0].id();
    let open = || {
        let mut window = at(PSYOPS);
        sending(&mut window, &["half.pdf", "failed.pdf", "there.pdf"]);
        window
    };
    let pause = Id::Dialog(InDialog::Pause(half(&open())));
    support::a_press_is_for_what_it_did(
        open,
        &pause,
        |window| hear(window, 0, Heard::Failed(gone())),
        |window| format!("{:?}", state(window).upload(half(window)).unwrap().stage()),
    );
}
