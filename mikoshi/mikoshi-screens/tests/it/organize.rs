//! Making, renaming, moving, and deleting, as a person does each in its dialog, by the keyboard, and as a tool is told of
//! it, on contexts that are kept as the service keeps them.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{
    self, Announced, go_to, in_view, open_at, press, rest, says, start, state, tab_to,
};
use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::error::Error;
use mikoshi_domain::events;
use mikoshi_domain::filter::Op;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::item;
use mikoshi_fixture::contexts::{Context as Kept, Contexts, Refusal as Answered};
use mikoshi_screens::Feed;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Change, Command, Field, FilterEdit, Kind, Refusal, Task};
use mikoshi_state::focus::{InDialog, InFilter, InPane, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Heard, Names, Outcome, Request, Source, Trouble};
use mikoshi_state::settings::TextSize;
use mikoshi_state::tree::RowKey;
use native_contract::{Driver, Mark};
use native_core::error::Error as ServiceError;
use native_core::page::Page;
use native_interface::aria::{Action, Role};
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Point, Wheel};
use serde::de::DeserializeOwned;

pub fn numbered(number: usize) -> String {
    format!("01a28f30-0000-7000-8000-{number:012}")
}

pub fn id(number: usize) -> ContextId {
    numbered(number).parse().unwrap()
}

pub const SHARE: usize = 1;
pub const PSYOPS: usize = 2;
pub const TAPES: usize = 3;
pub const TOUR: usize = 4;
pub const RECORDS: usize = 5;
pub const ITEM: usize = 90;

/// The state over contexts that are kept, answered at once.
pub struct Service {
    pub held: Contexts,
    /// The contexts that the one item is in.
    places: Vec<usize>,
    /// Which conditions are refused, whatever they are.
    refused: Vec<usize>,
    /// Whether an answer to a change comes.
    is_silent: bool,
    /// Whether that answer comes as the next command runs, such as a letter that is typed.
    comes_with_a_command: bool,
    /// How often it was told to delete a context or an item.
    pub deleted: usize,
}

fn parse<T: DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).unwrap()
}

pub fn context(kept: &Kept) -> Context {
    parse(&kept.json())
}

pub fn failed((status, body): Answered) -> Error {
    let body: serde_json::Value = parse(&body);
    if let Some(descendants) = body["descendants"].as_u64() {
        return Error::Unconfirmed { descendants };
    }
    let detail = body["detail"].as_str().unwrap_or_default();
    let problem = serde_json::json!({
        "type": "about:blank", "title": "Refused", "status": status, "detail": detail, "instance": "/api",
    });
    Error::Service(ServiceError::Refused(parse(&problem.to_string())))
}

pub fn page<T>(items: Vec<T>) -> Page<T> {
    Page {
        size: 100,
        more: false,
        next: None,
        page: Some(1),
        total: Some(items.len() as u64),
        items,
    }
}

impl Service {
    fn item(&self) -> ItemDetail {
        let own = item(&numbered(ITEM), "tape.pdf");
        let mut own: serde_json::Value = parse(&own);
        own["contexts"] = self.places.iter().map(|it| numbered(*it)).collect();
        parse(&own.to_string())
    }

    fn change(&self, change: &Change) -> Result<Outcome, Error> {
        let held = &self.held;
        Ok(match change {
            Change::CreateContext(new) => {
                if !self.refused.is_empty() && new.filter.is_some() {
                    return Err(Error::Conditions {
                        refused: self.refused.clone(),
                        detail: "filter[1]: duration takes seconds".to_owned(),
                    });
                }
                let filter = new.filter.as_ref().map(|_| serde_json::json!([]));
                let made = held.create(&new.parent.to_string(), new.name.as_str(), filter);
                let mut made = made.map_err(failed)?;
                // How it is kept says nothing of what the conditions are.
                made.filter = None;
                Outcome::Created(context(&made))
            }
            Change::RenameContext(id, name) => {
                let before = held.find(&id.to_string()).map_err(failed)?;
                let after = held
                    .rename(&id.to_string(), name.as_str())
                    .map_err(failed)?;
                let (before, after) = (context(&before), context(&after));
                Outcome::Altered { before, after }
            }
            Change::MoveContext(id, to) => {
                let before = held.find(&id.to_string()).map_err(failed)?;
                let after = held.relocate(&id.to_string(), &to.parent.to_string(), None);
                let (before, after) = (context(&before), context(&after.map_err(failed)?));
                Outcome::Altered { before, after }
            }
            Change::DeleteContext {
                context,
                descendants,
            } => {
                let gone = held.delete(&context.to_string(), *descendants);
                gone.map_err(failed)?;
                Outcome::Deleted
            }
            Change::DeleteItem(_) => Outcome::ItemDeleted,
            _ => panic!("{change:?}"),
        })
    }
}

impl support::Service for Service {
    fn answer(&mut self, request: &Request) -> Option<Answer> {
        Some(match request {
            Request::Path(id) => {
                let way = self.held.path(&id.to_string()).map_err(failed);
                let way = way.map(|way| {
                    let way: Vec<Context> = way.iter().map(context).collect();
                    Path::try_from(way).unwrap()
                });
                Answer::Path(way)
            }
            Request::Children(_, parent, _) => {
                let below = self.held.children(&parent.to_string()).map_err(failed);
                Answer::Children(below.map(|below| {
                    let mut below: Vec<Context> = below.iter().map(context).collect();
                    below.sort_by(|a, b| a.name().cmp(b.name()));
                    page(below.into_iter().map(Ok).collect())
                }))
            }
            Request::Covered(..) => Answer::Covered(Ok(Covered {
                page: page(Vec::new()),
                below: Vec::new(),
            })),
            Request::Item(_) => Answer::Item(Box::new(Ok(self.item()))),
            Request::Names(_, contexts, _) => Answer::Names(Names {
                contexts: contexts
                    .iter()
                    .filter_map(|id| {
                        let way = self.held.path(&id.to_string()).ok()?;
                        Some((
                            *id,
                            Path::try_from(way.iter().map(context).collect::<Vec<_>>()).ok()?,
                        ))
                    })
                    .collect(),
                ..Names::default()
            }),
            Request::Pause(_) => Answer::Paused,
            Request::Change(change, _) => {
                if matches!(change, Change::DeleteContext { .. } | Change::DeleteItem(_)) {
                    self.deleted += 1;
                }
                if self.is_silent {
                    return None;
                }
                Answer::Change(self.change(change).map_err(Trouble::Failed))
            }
            _ => return None,
        })
    }

    fn hear(&mut self) {
        if std::mem::take(&mut self.comes_with_a_command) {
            self.is_silent = false;
        }
    }
}

pub type Shown = support::Shown<Service>;

/// ```text
/// root
///   share
///     psyops
///       tapes
///     records (query)
///   tour
/// ```
pub fn opened(path: &str, size: (f32, f32), text: TextSize) -> Shown {
    let own = |number: usize, parent: &str, name: &str| Kept::new(&numbered(number), parent, name);
    let root = ContextId::ROOT.to_string();
    let query = Kept {
        filter: Some(parse(r#"[{"field":"route","op":"eq","value":"record"}]"#)),
        ..own(RECORDS, &numbered(SHARE), "records")
    };
    let contexts = [
        own(SHARE, &root, "share"),
        own(PSYOPS, &numbered(SHARE), "psyops"),
        own(TAPES, &numbered(PSYOPS), "tapes"),
        own(TOUR, &root, "tour"),
        query,
    ];
    let service = Service {
        held: Contexts::new(contexts, |number| numbered(100 + number)),
        places: vec![PSYOPS, TOUR],
        refused: Vec::new(),
        is_silent: false,
        comes_with_a_command: false,
        deleted: 0,
    };
    open_at(start(Location::read(path), text), service, size)
}

pub fn at(number: usize) -> Shown {
    let path = format!("/contexts/{}", numbered(number));
    opened(&path, (1280.0, 720.0), TextSize::default())
}

pub fn begin(window: &mut Shown, task: Task) {
    let word = match task {
        Task::CreateContext => "New context",
        Task::RenameContext => "Rename",
        Task::MoveContext => "Move",
        Task::EditRules => "Tool rules",
        _ => "Delete",
    };
    support::act(window, &Id::View(InView::Begin(task)), word);
    assert!(state(window).dialog().is_some(), "{task:?} opens");
}

fn dialog(at: InDialog) -> Id {
    Id::Dialog(at)
}

fn row(number: usize) -> Id {
    dialog(InDialog::Row(RowKey::Context(id(number))))
}

fn pane_row(number: usize) -> Id {
    Id::Pane(InPane::Row(RowKey::Context(id(number))))
}

const NAME: Id = Id::Dialog(InDialog::Name);
const CONFIRM: Id = Id::Dialog(InDialog::Confirm);

fn parent(window: &mut Shown, number: usize) -> Option<String> {
    let kept = window
        .app_mut()
        .app
        .feed_mut()
        .answer
        .held
        .find(&numbered(number))
        .ok()?;
    kept.parent
}

/// A delete says which context goes and how many go with it, is marked as what destroys by more than its colour, and is
/// done once. The reader is left at the context it was in, with the focus on something that is there.
#[test]
fn a_context_is_deleted_after_it_is_named_with_what_goes_with_it() {
    let mut window = at(PSYOPS);
    begin(&mut window, Task::DeleteContext);
    assert_eq!(
        support::words(&window, Region::Subject).unwrap(),
        "Delete share/psyops?"
    );
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    assert!(parent(&mut window, PSYOPS).is_some(), "it asks once more");
    // A key that is on its way confirms nothing, and a tool hears what is asked now.
    let top = dialog(InDialog::Top);
    assert_eq!(window.app().focus(), Some(&top));
    let about = support::heard(&window, &top).unwrap().description.clone();
    assert!(about.is_some_and(|it| it.contains("1 descendant")));
    assert_eq!(
        support::words(&window, Region::Costs).unwrap(),
        "It has 1 descendant, which the delete removes too."
    );
    assert_eq!(
        support::heard(&window, &CONFIRM).unwrap().label.as_deref(),
        Some("Delete it and its 1 descendant")
    );
    assert!(has_glyph(&window, &CONFIRM), "a mark, not its colour alone");
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    assert!(state(&window).dialog().is_none());
    assert_eq!(parent(&mut window, PSYOPS), None);
    assert_eq!(state(&window).selected(), id(SHARE));
    let focus = window.app().focus().cloned();
    assert!(
        focus.is_some_and(|it| window.app().whole(&it).is_some()),
        "the focus is in view"
    );
    assert!(support::is_gone(&window, &pane_row(PSYOPS)));
    assert!(window.app().whole(&pane_row(SHARE)).is_some());
}

/// Whether something is drawn in a control beside words: a glyph is an outline, and a plain button has none.
fn has_glyph(window: &Shown, id: &Id) -> bool {
    let own = support::whole(window, id);
    let mut marks = window.app().marks().iter();
    marks.any(|mark| match mark {
        Mark::Path(path, ..) => path.bounds().is_some_and(|it| own.contains(it.center())),
        _ => false,
    })
}

/// An item's delete names each context that loses it.
#[test]
fn an_item_is_deleted_after_each_context_that_loses_it_is_named() {
    let path = format!("/contexts/{}/items/{}", numbered(PSYOPS), numbered(ITEM));
    let mut window = opened(&path, (390.0, 720.0), TextSize::default());
    support::act(&mut window, &Id::View(InView::Delete), "Delete");
    assert_eq!(
        support::words(&window, Region::Subject).unwrap(),
        "Delete tape.pdf?"
    );
    let costs = support::words(&window, Region::Costs).unwrap();
    let lines: Vec<&str> = costs.lines().collect();
    assert_eq!(
        lines,
        [
            "It is placed in 2 contexts, which lose it:",
            "\u{2022} share/psyops",
            "\u{2022} tour"
        ]
    );
    for line in ["share/psyops", "tour"] {
        assert!(says(&window, line), "{line} is drawn");
    }
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    assert!(state(&window).dialog().is_none());
    assert_eq!(state(&window).location(), Location::Context(id(PSYOPS)));
}

/// A count that changed asks again, in the same dialog, which says why and is not done until it is pressed again.
#[test]
fn a_delete_that_the_service_counts_otherwise_asks_again() {
    let mut window = at(SHARE);
    begin(&mut window, Task::DeleteContext);
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    let costs = support::words(&window, Region::Costs).unwrap();
    assert!(costs.contains("3 descendants"), "{costs}");
    let made = window
        .app_mut()
        .app
        .feed_mut()
        .answer
        .held
        .create(&numbered(TAPES), "reel", None);
    assert!(made.is_ok());
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    assert!(parent(&mut window, SHARE).is_some(), "nothing is deleted");
    let costs = support::words(&window, Region::Costs).unwrap();
    assert!(costs.contains("4 descendants"), "{costs}");
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    assert_eq!(parent(&mut window, SHARE), None, "it is agreed to");
}

/// The tree of the dialog is a tree of its own: keys go through it, a query context can't be chosen, and what is chosen is
/// said by its way.
#[test]
fn a_context_is_moved_to_one_chosen_by_keys_in_a_tree_of_the_dialog() {
    for (size, text) in [
        ((1280.0, 720.0), TextSize::default()),
        ((390.0, 500.0), TextSize::Largest),
    ] {
        let path = format!("/contexts/{}", numbered(TAPES));
        let mut window = opened(&path, size, text);
        begin(&mut window, Task::MoveContext);
        assert_eq!(
            support::words(&window, Region::Subject).unwrap(),
            "Move share/psyops/tapes under the context chosen below."
        );
        assert_eq!(
            support::words(&window, Region::Chosen).unwrap(),
            "New parent: none chosen"
        );
        assert_eq!(
            support::heard(&window, &Id::Region(Region::Targets))
                .unwrap()
                .role,
            Role::Tree
        );
        assert!(support::heard(&window, &CONFIRM).unwrap().disabled);
        let root = dialog(InDialog::Row(RowKey::Context(ContextId::ROOT)));
        assert_eq!(window.app().focus(), Some(&root), "it opens on the tree");
        press(&mut window, Key::Down);
        assert_eq!(window.app().focus(), Some(&row(SHARE)));
        press(&mut window, Key::Down);
        assert_eq!(window.app().focus(), Some(&pane_row(TOUR)));
        assert!(window.app().whole(&row(TOUR)).is_some(), "it is in view");
        press(&mut window, Key::Enter);
        assert_eq!(
            support::words(&window, Region::Chosen).unwrap(),
            "New parent: tour"
        );
        assert_eq!(
            support::heard(&window, &row(TOUR)).unwrap().selected,
            Some(true)
        );
        go_to(&mut window, &CONFIRM);
        press(&mut window, Key::Enter);
        assert!(state(&window).dialog().is_none());
        assert_eq!(parent(&mut window, TAPES), Some(numbered(TOUR)));
        assert_eq!(state(&window).selected(), id(TAPES), "it is where it was");
        if size.0 > 768.0 {
            let shown = window.app().whole(&pane_row(TAPES));
            assert!(shown.is_some(), "the pane's tree shows where it went");
        }
    }
}

/// A click chooses as Enter does. One that can't take it is refused in the dialog, where another can be chosen.
#[test]
fn a_context_is_chosen_by_a_click_and_another_after_a_refusal() {
    let mut window = at(TOUR);
    begin(&mut window, Task::MoveContext);
    window.ask(Action::Expand, node_id(&row(SHARE)));
    rest(&mut window);
    window.click(support::whole(&window, &row(RECORDS)).center());
    rest(&mut window);
    assert_eq!(
        support::words(&window, Region::Chosen).unwrap(),
        "New parent: share/records"
    );
    // The service refuses it, and the dialog says why and stays, for another to be chosen.
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    let why = support::words(&window, Region::Trouble).unwrap();
    assert!(why.contains("a query context is a leaf"), "{why}");
    window.click(support::whole(&window, &row(PSYOPS)).center());
    rest(&mut window);
    assert_eq!(
        support::words(&window, Region::Chosen).unwrap(),
        "New parent: share/psyops"
    );
    // Another dialog starts afresh.
    press(&mut window, Key::Escape);
    begin(&mut window, Task::MoveContext);
    assert_eq!(
        support::words(&window, Region::Chosen).unwrap(),
        "New parent: none chosen"
    );
}

/// In a low window with large text, the row that has the focus shows, both as the dialog opens and as the arrows move it;
/// the wheel moves the dialog's tree alone, and another dialog's tree begins at its top.
#[test]
fn a_low_dialog_shows_the_row_with_the_focus_and_its_tree_scrolls_alone() {
    let path = format!("/contexts/{}", numbered(TAPES));
    let mut window = opened(&path, (1280.0, 400.0), TextSize::Largest);
    let root = Id::Dialog(InDialog::Row(RowKey::Context(ContextId::ROOT)));
    let shows = |window: &Shown, id: &Id| window.app().whole(id).is_some();
    let open = |window: &mut Shown| {
        let begin = Command::Begin(Task::MoveContext);
        assert_eq!(window.app_mut().app.feed_mut().run(begin), Ok(()));
        rest(window);
        assert_eq!(window.app().focus(), Some(&root));
        assert!(shows(window, &root), "{:?}", support::whole(window, &root));
        window.ask(Action::Expand, node_id(&row(SHARE)));
        rest(window);
        support::whole(window, &root)
    };
    let top = open(&mut window);
    // Over the tree, which moves alone, and over the dialog's bare edge beside it, which moves the dialog. That
    // opens as far down as it goes, to show the tree, so it moves up.
    let body = support::whole(&window, &Id::Region(Region::Body));
    let edge = Point::new(body.left + 2.0, body.center().y);
    let mut before = top;
    for (at, points) in [(top.center(), -10.0), (edge, 10.0)] {
        window.point(at);
        window.frame();
        window.wheel(Wheel { lines: 0.0, points });
        rest(&mut window);
        let now = support::extent(&window, &root);
        let by = now.bottom - before.bottom;
        assert!((by - points).abs() < 1.0, "{at:?}: it moved by {by}");
        before = now;
    }
    for to in [SHARE, PSYOPS, RECORDS] {
        press(&mut window, Key::Down);
        assert_eq!(window.app().focus(), Some(&row(to)));
        assert!(
            shows(&window, &row(to)),
            "{:?}",
            support::whole(&window, &row(to))
        );
    }
    // Closed and opened between two frames, it isn't the same dialog either.
    let close = Command::Close;
    assert_eq!(window.app_mut().app.feed_mut().run(close), Ok(()));
    assert_eq!(open(&mut window), top);
}

/// A field is told as disabled only where nothing can be typed in it. That the dialog can't be confirmed yet is its button's
/// to say, and what is wrong with one field isn't said of another.
#[test]
fn a_field_that_can_be_typed_in_is_told_as_enabled_whatever_else_is_wrong() {
    let mut window = at(SHARE);
    let begin = Command::Begin(Task::CreateContext);
    assert_eq!(window.app_mut().app.feed_mut().run(begin), Ok(()));
    rest(&mut window);
    let name = support::heard(&window, &NAME).unwrap();
    assert_eq!((name.disabled, name.description.clone()), (false, None));
    go_to(&mut window, &dialog(InDialog::Kind));
    press(&mut window, Key::Right);
    let of = |at: InFilter| dialog(InDialog::Filter(at));
    go_to(&mut window, &of(InFilter::Add));
    press(&mut window, Key::Enter);
    go_to(&mut window, &of(InFilter::Value(0)));
    go_to(&mut window, &of(InFilter::Value(1)));
    window.text("record");
    rest(&mut window);
    let [first, second] =
        [0, 1].map(|it| support::heard(&window, &of(InFilter::Value(it))).unwrap());
    let faults = [&first, &second].map(|it| (it.disabled, it.invalid));
    assert_eq!(faults, [(false, true), (false, false)]);
    assert!(
        first
            .description
            .as_deref()
            .is_some_and(|it| it.contains("needs a value"))
    );
    let of_the_first = second.description.as_deref().map(|it| it.contains("needs"));
    assert_ne!(of_the_first, Some(true), "{:?}", second.description);
    let confirm = support::heard(&window, &CONFIRM).unwrap();
    assert!(confirm.disabled && confirm.description.is_some());
}

/// The filter's conditions are filled in by the keyboard, each with its number, and those that are refused say so, to a
/// tool too. What is typed in one after says nothing of it any more.
#[test]
fn a_refused_condition_is_marked_until_it_is_changed() {
    for (size, text) in [
        ((1280.0, 720.0), TextSize::default()),
        ((390.0, 500.0), TextSize::Largest),
    ] {
        let path = format!("/contexts/{}", numbered(SHARE));
        let mut window = opened(&path, size, text);
        window.app_mut().app.feed_mut().answer.refused = vec![1];
        let begin = Command::Begin(Task::CreateContext);
        assert_eq!(window.app_mut().app.feed_mut().run(begin), Ok(()));
        rest(&mut window);
        assert_eq!(window.app().focus(), Some(&NAME));
        assert_eq!(
            support::words(&window, Region::Subject).unwrap(),
            "Under share"
        );
        window.text("receipts");
        rest(&mut window);
        go_to(&mut window, &dialog(InDialog::Kind));
        press(&mut window, Key::Right);
        assert_eq!(kind(&window), Some(Kind::Query));
        let of = |at: InFilter| dialog(InDialog::Filter(at));
        go_to(&mut window, &of(InFilter::Add));
        press(&mut window, Key::Enter);
        for index in [0, 1] {
            go_to(&mut window, &of(InFilter::Value(index)));
            window.text("record");
            rest(&mut window);
        }
        assert!(says(&window, "1.") && says(&window, "2."));
        assert!(!says(&window, "Refused"));
        go_to(&mut window, &CONFIRM);
        press(&mut window, Key::Enter);
        let marked = |window: &Shown, index: usize| {
            let value = support::heard(window, &of(InFilter::Value(index))).unwrap();
            let is_told = value
                .description
                .as_deref()
                .is_some_and(|it| it.contains("Refused"));
            assert_eq!(is_told, value.invalid, "why is told with it");
            value.invalid
        };
        assert_eq!([0, 1].map(|it| marked(&window, it)), [false, true]);
        let mut marks = window.app().marks().iter();
        let is_drawn = |mark: &Mark| matches!(mark, Mark::Text(text) if text.text == "Refused");
        assert!(marks.any(is_drawn), "it is said on its row");
        let why = support::words(&window, Region::Trouble).unwrap();
        assert!(why.contains("condition 2"), "{why}");
        assert_eq!(
            state(&window).dialog().and_then(|it| it.text(Field::Name)),
            Some("receipts")
        );
        go_to(&mut window, &of(InFilter::Value(1)));
        window.text("s");
        rest(&mut window);
        assert!(!marked(&window, 1), "it is another now");
        window.app_mut().app.feed_mut().answer.refused.clear();
        go_to(&mut window, &CONFIRM);
        press(&mut window, Key::Enter);
        assert!(state(&window).dialog().is_none());
    }
}

fn kind(window: &Shown) -> Option<Kind> {
    match state(window).dialog()? {
        mikoshi_state::dialog::Dialog::CreateContext { kind, .. } => Some(*kind),
        _ => None,
    }
}

/// As in a file manager: what is typed takes the place of the old name. Never later, as when what the service refused is to be
/// mended, or as a person clicks in it again.
#[test]
fn rename_opens_with_the_old_name_selected_and_only_then() {
    let mut window = at(SHARE);
    let name = |window: &Shown| {
        let dialog = state(window).dialog();
        dialog
            .and_then(|it| it.text(Field::Name))
            .map(str::to_owned)
    };
    begin(&mut window, Task::RenameContext);
    assert_eq!(name(&window).as_deref(), Some("share"));
    for letter in ["t", "o", "u", "r"] {
        window.text(letter);
        rest(&mut window);
    }
    assert_eq!(name(&window).as_deref(), Some("tour"));
    press(&mut window, Key::Enter);
    assert!(state(&window).dialog().is_some(), "that name is taken");
    assert_eq!(window.app().focus(), Some(&NAME));
    window.text("s");
    rest(&mut window);
    assert_eq!(name(&window).as_deref(), Some("tours"));
    window.tab(false);
    rest(&mut window);
    assert_ne!(window.app().focus(), Some(&NAME));
    window.click(support::whole(&window, &NAME).center());
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&NAME));
    window.text("s");
    rest(&mut window);
    assert_eq!(name(&window).as_deref(), Some("tourss"), "they came back");
}

/// What the service refuses is said in the dialog, which stays with what was typed; the name can then be changed, and the
/// tree shows what was done, and the focus goes back to what opened the dialog.
#[test]
fn a_name_that_is_taken_keeps_the_dialog_and_a_free_one_is_taken_at_once() {
    let mut window = at(SHARE);
    begin(&mut window, Task::RenameContext);
    assert_eq!(
        support::words(&window, Region::Subject).unwrap(),
        "Rename share"
    );
    let write = |window: &mut Shown, name: &str| {
        window.select_all();
        rest(window);
        window.text(name);
        rest(window);
        press(window, Key::Enter);
    };
    write(&mut window, "tour");
    assert!(state(&window).dialog().is_some(), "it stays");
    let trouble = support::heard(&window, &Id::Region(Region::Trouble)).unwrap();
    assert_eq!(trouble.role, Role::Alert);
    assert_eq!(window.app().focus(), Some(&NAME));
    assert_eq!(
        state(&window).dialog().and_then(|it| it.text(Field::Name)),
        Some("tour")
    );
    write(&mut window, "shared");
    assert!(state(&window).dialog().is_none());
    assert_eq!(
        support::heard(&window, &pane_row(SHARE))
            .unwrap()
            .label
            .as_deref(),
        Some("shared, explicit")
    );
    let opener = Id::View(InView::Begin(Task::RenameContext));
    assert_eq!(window.app().focus(), Some(&opener));
}

/// The same actions are there for each context. The root can't be renamed, moved or deleted, and a query context holds no other:
/// each that can't be used says why.
#[test]
fn what_cannot_be_done_on_a_context_says_why() {
    let tasks = [
        Task::CreateContext,
        Task::RenameContext,
        Task::MoveContext,
        Task::EditRules,
        Task::DeleteContext,
    ];
    let usable = |path: &str| {
        let window = opened(path, (1280.0, 720.0), TextSize::default());
        tasks.map(|task| {
            let at = node_id(&Id::View(InView::Begin(task)));
            let node = window.told(|heard| heard.nodes[&at].clone());
            let is_said = node.description.is_some();
            assert_eq!(node.disabled, is_said, "{task:?} says why");
            !node.disabled
        })
    };
    assert_eq!(usable("/"), [true, false, false, true, false]);
    let query = format!("/contexts/{}", numbered(RECORDS));
    assert_eq!(usable(&query), [false, true, true, true, true]);
}

/// The same five in the same order at every width, all in sight or the last ones in a menu, and each is done from there by the
/// keyboard. What a dialog was opened from has the focus again as that is closed.
#[test]
fn what_can_be_done_with_a_context_is_done_by_the_keyboard_at_every_width() {
    let all = [
        (Task::CreateContext, "New context"),
        (Task::RenameContext, "Rename"),
        (Task::MoveContext, "Move"),
        (Task::EditRules, "Tool rules"),
        (Task::DeleteContext, "Delete"),
    ];
    let path = format!("/contexts/{}", numbered(SHARE));
    let mut menus = 0;
    for width in [1280.0, 900.0, 640.0, 390.0, 320.0] {
        for text in [TextSize::default(), TextSize::Largest] {
            let case = format!("{width}, {text:?}");
            let mut window = opened(&path, (width, 720.0), text);
            let (shown, menu) = support::actions(&window);
            let first = Id::View(InView::Begin(Task::CreateContext));
            assert_eq!(
                shown.first(),
                Some(&first),
                "{case}: the main one is hidden"
            );
            assert_ne!(menu.len(), 1, "{case}");
            menus += usize::from(!menu.is_empty());
            // They end where everything ends, also where the tabs leave them the least room.
            let view = support::extent(&window, &Id::Region(Region::View));
            let margin = support::extent(&window, &Id::View(InView::Context)).left - view.left;
            let last = if menu.is_empty() {
                shown.last().unwrap()
            } else {
                &Id::More
            };
            let right = support::extent(&window, last).right;
            assert!(
                (view.right - margin - right).abs() < 1.0,
                "{case}: {last:?} ends at {right}"
            );
            // They fold as far as they can before they take a line of their own.
            let main = support::extent(&window, &first);
            let tab = support::extent(&window, &Id::View(InView::Context));
            if main.top >= tab.bottom {
                assert_eq!(shown.len(), 1, "{case}: {shown:?}");
                assert!(main.width() < 1.2 * main.height(), "{case}: {main:?}");
            }
            for (at, (task, word)) in all.into_iter().enumerate() {
                let id = Id::View(InView::Begin(task));
                let from = match shown.get(at) {
                    Some(own) => {
                        assert_eq!(*own, id, "{case}");
                        support::whole(&window, own);
                        id.clone()
                    }
                    None => {
                        assert_eq!(menu[at - shown.len()], (word.to_owned(), None), "{case}");
                        Id::More
                    }
                };
                support::act(&mut window, &id, word);
                assert!(state(&window).dialog().is_some(), "{case}: {word}");
                press(&mut window, Key::Escape);
                rest(&mut window);
                assert!(state(&window).dialog().is_none(), "{case}: {word}");
                assert_eq!(window.app().focus(), Some(&from), "{case}: {word}");
            }
            support::apart(&window, &case);
        }
    }
    assert!((3..10).contains(&menus), "{menus}");
}

/// A window that becomes narrower while an action has the focus takes that to the menu that the action is in now, and back to
/// it as there is room again, also while others are still in the menu. Who came to the menu by themselves stays there.
#[test]
fn the_focus_goes_with_an_action_into_the_menu_and_out_again() {
    let of = |task| Id::View(InView::Begin(task));
    let (delete, rename) = (of(Task::DeleteContext), of(Task::RenameContext));
    let mut window = at(SHARE);
    let to = |window: &mut Shown, wide: f32| {
        window.resize((wide, 720.0));
        rest(window);
        support::actions(window)
    };
    // The first width at which Rename shows and others are in the menu still, and one at which it is in there too.
    let is_between = |(shown, menu): (Vec<Id>, Vec<_>)| shown.contains(&rename) && !menu.is_empty();
    let mut widths = (0..50).map(|step| 320.0 + 10.0 * step as f32);
    let between = widths.find(|wide| is_between(to(&mut window, *wide)));
    let (between, narrow) = (between.unwrap(), 320.0);
    for (own, wide) in [(delete, 1280.0), (rename, between)] {
        to(&mut window, wide);
        go_to(&mut window, &own);
        for _ in 0..2 {
            to(&mut window, narrow);
            assert_eq!(window.app().focus(), Some(&Id::More), "{own:?}");
            to(&mut window, wide);
            assert_eq!(window.app().focus(), Some(&own), "{own:?}");
        }
        to(&mut window, narrow);
        for is_back in [true, false] {
            window.tab(is_back);
            rest(&mut window);
        }
        to(&mut window, between);
        assert_eq!(window.app().focus(), Some(&Id::More), "{own:?}: by Tab");
    }
}

/// Who left the view while an action was in the menu, and has gone to the tree since, keeps the focus there as they come back to a
/// window with room for all.
#[test]
fn who_has_gone_to_the_tree_since_isnt_taken_back_to_the_action() {
    let mut window = at(SHARE);
    go_to(&mut window, &Id::View(InView::Begin(Task::DeleteContext)));
    window.resize((320.0, 720.0));
    rest(&mut window);
    assert_eq!(window.app().focus(), Some(&Id::More));
    let elsewhere = Command::Open(Location::Context(id(TOUR)));
    window.app_mut().app.ask(elsewhere);
    rest(&mut window);
    window.resize((1280.0, 720.0));
    rest(&mut window);
    go_to(&mut window, &pane_row(TOUR));
    window.app_mut().app.ask(Command::Back);
    rest(&mut window);
    assert_eq!(state(&window).location(), Location::Context(id(SHARE)));
    assert_eq!(window.app().focus(), Some(&pane_row(TOUR)));
}

/// The answer to what a person asked in a dialog closes it whenever it comes, also as a letter they type on is taken over,
/// when the frame has drawn the field already. The window panics where an accessibility tool is sent what isn't a whole tree,
/// as the system's library ends the program.
#[test]
fn a_person_types_on_as_the_answer_to_a_new_name_closes_its_dialog() {
    for begun in [Task::CreateContext, Task::RenameContext] {
        let mut window = at(SHARE);
        begin(&mut window, begun);
        window.select_all();
        window.text("harbor");
        rest(&mut window);
        window.app_mut().app.feed_mut().answer.is_silent = true;
        press(&mut window, Key::Enter);
        for letter in ["a", "b"] {
            window.text(letter);
            rest(&mut window);
        }
        assert!(state(&window).dialog().is_some(), "{begun:?} waits");
        window.app_mut().app.feed_mut().answer.comes_with_a_command = true;
        window.text("c");
        window.frame();
        assert!(state(&window).dialog().is_none(), "{begun:?} is done");
        // Shortcuts of the page's, and a Space, which would press what has the focus now.
        for letter in ['s', '?', 'c', 'n'] {
            window.press(Key::Char(letter), Modifiers::NONE);
            window.press(Key::Space, Modifiers::NONE);
        }
        window.rest();
        assert_ne!(window.app().focus(), Some(&NAME));
        assert_eq!(state(&window).dialog(), None, "{begun:?}");
        assert!(state(&window).shows_contexts(), "{begun:?}");
        assert!(!state(&window).shows_notices(), "{begun:?}");
    }
}

/// While what a dialog sent is on its way, a person who types on hears once that it is, and no letter shows in the field and
/// goes again. The next time it is news.
#[test]
fn what_is_typed_while_a_change_is_sent_is_refused_once_and_never_shows() {
    let why = Refusal::Busy.to_string();
    let mut window = at(SHARE);
    let mut heard = Announced::default();
    for (number, (begun, name)) in [
        (Task::CreateContext, "harbor"),
        (Task::RenameContext, "pier"),
    ]
    .into_iter()
    .enumerate()
    {
        window.app_mut().app.feed_mut().answer.is_silent = false;
        begin(&mut window, begun);
        window.select_all();
        window.text(name);
        rest(&mut window);
        window.app_mut().app.feed_mut().answer.is_silent = true;
        press(&mut window, Key::Enter);
        heard.hear(&window);
        assert_eq!(
            heard.times(&why),
            number,
            "{begun:?}: nothing is refused yet"
        );
        for letter in "a longer name".chars() {
            window.text(&letter.to_string());
            for _ in 0..3 {
                window.frame();
                let value = support::heard(&window, &NAME).unwrap().value.clone();
                assert_eq!(value.as_deref(), Some(name), "{begun:?}: {letter:?}");
                heard.hear(&window);
            }
        }
        assert_eq!(heard.times(&why), number + 1, "{begun:?}: {:?}", heard.said);
        window.app_mut().app.feed_mut().answer.is_silent = false;
        rest(&mut window);
        assert!(state(&window).dialog().is_none(), "{begun:?} is done");
        heard.hear(&window);
    }
}

/// An answer that never comes leaves the dialog there, and what was asked for is asked once however often it is pressed.
#[test]
fn a_delete_that_waits_for_its_answer_is_not_pressed_again() {
    let mut window = at(TOUR);
    window.app_mut().app.feed_mut().answer.is_silent = true;
    begin(&mut window, Task::DeleteContext);
    go_to(&mut window, &CONFIRM);
    for _ in 0..3 {
        press(&mut window, Key::Enter);
    }
    let waits = state(&window).waits_for();
    let sent = waits
        .iter()
        .filter(|it| matches!(it.request, Request::Change(..)));
    assert_eq!(sent.count(), 1);
    assert!(support::heard(&window, &CONFIRM).unwrap().disabled);
    assert!(parent(&mut window, TOUR).is_some());
}

/// A message that was written in a chat of what is deleted, and not sent, is said to go with it; one elsewhere isn't.
#[test]
fn a_message_that_was_not_sent_is_said_to_go_with_the_context_of_its_chat() {
    for (written, deleted, is_lost) in [
        (PSYOPS, PSYOPS, true),
        (PSYOPS, SHARE, true),
        (TOUR, SHARE, false),
        (SHARE, PSYOPS, false),
    ] {
        let path = format!("/contexts/{}/chat", numbered(written));
        let mut window = opened(&path, (1280.0, 720.0), TextSize::default());
        let write = Command::Write(Field::Message, "What is in them?".to_owned());
        let open = Command::Open(Location::Context(id(deleted)));
        for command in [write, open, Command::Begin(Task::DeleteContext)] {
            assert_eq!(window.app_mut().app.feed_mut().run(command), Ok(()));
            rest(&mut window);
        }
        assert_eq!(
            says(&window, "haven't sent"),
            is_lost,
            "{written} in {deleted}"
        );
    }
}

/// What is wrong with what a person filled in is said by its field, to who sees it and to a tool, once they have been at it
/// and gone on: not while they are at it for the first time. A name of spaces alone is none, as an empty one is.
#[test]
fn a_field_says_what_is_wrong_with_it_once_a_person_has_been_there() {
    for (size, text) in [
        ((1280.0, 720.0), TextSize::default()),
        ((390.0, 500.0), TextSize::Largest),
    ] {
        let path = format!("/contexts/{}", numbered(SHARE));
        let mut window = opened(&path, size, text);
        let begin = Command::Begin(Task::CreateContext);
        assert_eq!(window.app_mut().app.feed_mut().run(begin), Ok(()));
        rest(&mut window);
        let value = dialog(InDialog::Filter(InFilter::Value(0)));
        // A tool is told from the start why it can't be sent yet, but not that the field is wrong.
        let about = |window: &Shown, id: &Id| {
            let node = support::heard(window, id).unwrap();
            let why = node.description.clone().filter(|_| node.invalid);
            assert_eq!(node.invalid, why.is_some(), "why is told with it");
            why
        };
        window.text("  ");
        rest(&mut window);
        assert_eq!(about(&window, &NAME), None, "they are still at it");
        go_to(&mut window, &dialog(InDialog::Kind));
        let missing = "A context needs a name.";
        assert_eq!(about(&window, &NAME).as_deref(), Some(missing));
        assert!(support::heard(&window, &CONFIRM).unwrap().disabled);
        press(&mut window, Key::Right);
        assert_eq!(kind(&window), Some(Kind::Query));
        assert_eq!(about(&window, &value), None, "nobody was there");
        go_to(&mut window, &value);
        assert_eq!(about(&window, &value), None, "they are still at it");
        go_to(&mut window, &dialog(InDialog::Filter(InFilter::Add)));
        // With what else keeps the context from being made.
        let (heard, why) = (about(&window, &value).unwrap(), "Route needs a value.");
        assert!(heard.ends_with(why), "{heard}");
        assert!(says(&window, why), "it is drawn as well");
        // It goes as soon as it is right.
        tab_to(&mut window, &value);
        window.text("record");
        rest(&mut window);
        assert_eq!(about(&window, &value), None);
        assert!(!says(&window, why));
        // That a list takes commas is said from the start.
        let commas = "commas between them";
        assert!(!says(&window, commas));
        let op = Command::EditFilter(FilterEdit::Op(0, Op::In));
        window.app_mut().app.ask(op);
        rest(&mut window);
        assert!(says(&window, commas));
        tab_to(&mut window, &NAME);
        window.text("receipts");
        rest(&mut window);
        assert_eq!(about(&window, &NAME), None);
        assert!(!support::heard(&window, &CONFIRM).unwrap().disabled);
        // Where it alone is wrong, it is told once.
        go_to(&mut window, &dialog(InDialog::Filter(InFilter::Add)));
        press(&mut window, Key::Enter);
        let second = dialog(InDialog::Filter(InFilter::Value(1)));
        go_to(&mut window, &second);
        tab_to(&mut window, &NAME);
        let heard = about(&window, &second).unwrap();
        assert_eq!(heard.matches(why).count(), 1, "{heard}");
    }
}

/// What a field says once it is left comes only as the press that left it ends, so that it moves nothing from under the
/// pointer: a press held on another control still does what that is for, at its very edge too.
#[test]
fn what_a_field_says_as_it_is_left_moves_nothing_that_is_pressed() {
    let mut window = at(SHARE);
    begin(&mut window, Task::CreateContext);
    window.app_mut().app.ask(Command::ChooseKind(Kind::Query));
    rest(&mut window);
    let of = |at: InFilter| dialog(InDialog::Filter(at));
    let count = |window: &Shown| {
        let filter = state(window).dialog().and_then(|it| it.filter());
        filter.map_or(0, |it| it.drafts().len())
    };
    window.click(support::whole(&window, &of(InFilter::Value(0))).center());
    rest(&mut window);
    let why = "Route needs a value.";
    let add = support::whole(&window, &of(InFilter::Add));
    let on = Point::new(add.center().x, add.top + 2.0);
    window.point(on);
    window.button(on, false, true);
    for _ in 0..4 {
        rest(&mut window);
    }
    assert!(!says(&window, why), "the press goes on");
    window.button(on, false, false);
    rest(&mut window);
    assert_eq!(count(&window), 2);
    assert!(says(&window, why));
}

/// What is chosen to move into stays by the button that goes ahead with it, whatever room there is and however long its
/// name: whole to a tool, on two lines at most to who sees it. The tree keeps room for the rows around the focus.
#[test]
fn what_is_chosen_stays_beside_the_button_that_moves_there() {
    let long = "a very long name ".repeat(11);
    let one = "W".repeat(190);
    for name in ["tour", long.trim(), one.as_str()] {
        for (size, text) in [
            ((1280.0, 720.0), TextSize::default()),
            ((390.0, 500.0), TextSize::Largest),
        ] {
            let case = format!("{} letters at {size:?}", name.len());
            let path = format!("/contexts/{}", numbered(TAPES));
            let mut window = opened(&path, size, text);
            let feed = window.app_mut().app.feed_mut();
            feed.answer.held.rename(&numbered(TOUR), name).unwrap();
            feed.answer
                .held
                .rename(&numbered(TAPES), &format!("{name}."))
                .unwrap();
            for command in [Command::Reload, Command::Begin(Task::MoveContext)] {
                window.app_mut().app.ask(command);
                rest(&mut window);
            }
            window.app_mut().app.ask(Command::ChooseParent(id(TOUR)));
            rest(&mut window);
            assert_eq!(
                support::words(&window, Region::Chosen).unwrap(),
                format!("New parent: {name}")
            );
            for _ in 0..3 {
                let (view, button) = (
                    support::whole(&window, &Id::Region(Region::Body)),
                    support::whole(&window, &CONFIRM),
                );
                let chosen = support::whole(&window, &Id::Region(Region::Chosen));
                let line = button.height();
                assert!(
                    window.app().whole(&Id::Region(Region::Chosen)).is_some()
                        && chosen.height() < 2.0 * line,
                    "{case}: {chosen:?}"
                );
                assert!(
                    chosen.top >= view.bottom && chosen.bottom <= button.bottom + line,
                    "{case}"
                );
                assert!(
                    chosen.right <= button.left || chosen.bottom <= button.top,
                    "{case}"
                );
                let marks = window.app().marks().iter();
                let drawn = marks
                    .filter(|it| matches!(it, Mark::Text(text) if text.rect.top >= view.bottom));
                assert!(drawn.count() >= 2, "{case}: it is drawn with the button");
                let row = window.app().focus().cloned().unwrap();
                let shown = window.app().places().filter(|(id, it, _)| {
                    let is_row = matches!(id, Id::Dialog(InDialog::Row(_)));
                    is_row && it.cut(&view).height() > 8.0
                });
                assert!(shown.count() >= 2, "{case}: the tree has room");
                in_view(&window, &row);
                press(&mut window, Key::Down);
            }
        }
    }
}

/// Each click in the dialog's tree is for the row that a person sees there (N15): what is chosen may take one line or two
/// beside the button, and the dialog, which stands in the window's middle, is as high with either.
#[test]
fn whatever_is_chosen_to_move_into_the_dialog_s_rows_keep_their_places() {
    let long = "a very long name ".repeat(5);
    for (size, text) in [
        ((1280.0, 720.0), TextSize::default()),
        ((1280.0, 720.0), TextSize::Largest),
        ((390.0, 1200.0), TextSize::default()),
        ((390.0, 1200.0), TextSize::Largest),
    ] {
        let path = format!("/contexts/{}", numbered(TAPES));
        let mut window = opened(&path, size, text);
        let held = &mut window.app_mut().app.feed_mut().answer.held;
        held.rename(&numbered(TOUR), long.trim()).unwrap();
        window.app_mut().app.ask(Command::Reload);
        rest(&mut window);
        window.app_mut().app.ask(Command::Begin(Task::MoveContext));
        rest(&mut window);
        let all = [0, SHARE, TOUR];
        let row = |number| match number {
            0 => dialog(InDialog::Row(RowKey::Context(ContextId::ROOT))),
            _ => row(number),
        };
        let places = |window: &Shown| all.map(|it| support::extent(window, &row(it)));
        let before = places(&window);
        for number in all {
            window.click(support::shows(&window, &row(number)).center());
            rest(&mut window);
            let chosen = support::words(&window, Region::Chosen).unwrap();
            assert!(!chosen.contains("none"), "{chosen}");
            assert_eq!(places(&window), before, "{chosen} at {size:?}, {text:?}");
        }
    }
}

/// What another client did, which the client hears of as it connects again.
pub fn another(window: &mut Shown, what: impl FnOnce(&mut Contexts)) {
    let feed = window.app_mut().app.feed_mut();
    what(&mut feed.answer.held);
    let mut listens = feed.state.listens().into_iter();
    let events = listens.find(|it| it.source == Source::Events).unwrap();
    let again = Heard::Events(events::Heard::Connected { missed: true });
    feed.state.hear(&events, again);
    window.app_mut().app.feed_mut().settle();
    rest(window);
}

/// An open dialog follows what another client does to what it is about: who sees it is told what changed, as a tool is, and
/// once that is gone the dialog says so, asks nothing any more, and can only be closed.
#[test]
fn a_dialog_tells_what_another_client_did_and_can_only_be_closed_once_that_is_gone() {
    let alert = |window: &Shown| {
        let said = support::words(window, Region::Trouble).unwrap();
        assert_eq!(
            support::heard(window, &Id::Region(Region::Trouble))
                .unwrap()
                .role,
            Role::Alert
        );
        assert!(says(window, &said), "it is drawn: {said}");
        said
    };
    let is_told =
        |window: &Shown, id: &Id| window.told(|heard| heard.nodes.contains_key(&node_id(id)));
    for task in [Task::DeleteContext, Task::MoveContext, Task::RenameContext] {
        let mut window = at(TAPES);
        begin(&mut window, task);
        if task == Task::DeleteContext {
            another(&mut window, |held| {
                held.rename(&numbered(TAPES), "reels").unwrap();
            });
            let said = alert(&window);
            assert!(said.contains("tapes until just now"), "{said}");
            assert!(
                support::words(&window, Region::Subject)
                    .unwrap()
                    .contains("reels")
            );
        }
        another(&mut window, |held| {
            held.delete(&numbered(TAPES), 0).unwrap();
        });
        let said = alert(&window);
        assert!(said.contains("is gone"), "{task:?}: {said}");
        let regions = [
            Region::Subject,
            Region::Costs,
            Region::Chosen,
            Region::Targets,
        ];
        for id in regions.map(Id::Region).into_iter().chain([CONFIRM, NAME]) {
            assert!(!is_told(&window, &id), "{task:?}: {id:?} is there");
        }
        go_to(&mut window, &dialog(InDialog::Close));
        press(&mut window, Key::Enter);
        assert!(state(&window).dialog().is_none());
    }
}

/// Another client deletes the context that a person is writing for: a new one's place, or the one to rename, before they
/// send it or as they do. The reason stands beside what they wrote, which stays to be copied, and goes nowhere.
#[test]
fn what_was_written_for_a_context_that_is_gone_stays_in_its_dialog_to_copy() {
    let value = dialog(InDialog::Filter(InFilter::Value(0)));
    let conditions = "record, and a long one";
    for (task, is_filtered) in [
        (Task::CreateContext, false),
        (Task::CreateContext, true),
        (Task::RenameContext, false),
    ] {
        for is_sent in [false, true] {
            let case = format!("{task:?}, filtered: {is_filtered}, sent: {is_sent}");
            let mut window = at(TAPES);
            begin(&mut window, task);
            window.select_all();
            window.text("harbor");
            rest(&mut window);
            let mut kept = vec![(NAME, "harbor")];
            if is_filtered {
                let feed = window.app_mut().app.feed_mut();
                for command in [
                    Command::ChooseKind(Kind::Query),
                    Command::Write(Field::Condition(0), conditions.to_owned()),
                ] {
                    assert_eq!(feed.run(command.clone()), Ok(()), "{command:?}");
                }
                rest(&mut window);
                kept.push((value.clone(), conditions));
            }
            let delete = |held: &mut Contexts| held.delete(&numbered(TAPES), 0).unwrap();
            if is_sent {
                delete(&mut window.app_mut().app.feed_mut().answer.held);
                press(&mut window, Key::Enter);
            } else {
                another(&mut window, delete);
            }
            assert!(state(&window).dialog_is_over(), "{case}");
            let gone = "share/psyops/tapes is gone: it was deleted.";
            let said = format!("{gone} What you wrote stays, to copy.");
            assert_eq!(
                support::words(&window, Region::Trouble).unwrap(),
                said,
                "{case}"
            );
            assert!(says(&window, &said), "{case}: it is drawn");
            assert_eq!(window.app().focus(), Some(&NAME), "{case}");
            for (field, text) in &kept {
                go_to(&mut window, field);
                window.text("more");
                rest(&mut window);
                assert_eq!(
                    support::heard(&window, field).unwrap().value.as_deref(),
                    Some(*text),
                    "{case}"
                );
                assert!(window.app().whole(field).is_some(), "{case}: it is in view");
                window.select_all();
                assert_eq!(window.copy().as_deref(), Some(*text), "{case}");
            }
            press(&mut window, Key::Enter);
            let waits = state(&window).waits_for().into_iter();
            let mut waits = waits.filter(|it| matches!(it.request, Request::Change(..)));
            assert!(waits.next().is_none(), "{case}: nothing is sent");
            let is_there = |id: &Id| window.told(|heard| heard.nodes.contains_key(&node_id(id)));
            assert!(!is_there(&CONFIRM), "{case}");
            go_to(&mut window, &dialog(InDialog::Close));
            press(&mut window, Key::Enter);
            assert!(state(&window).dialog().is_none(), "{case}");
        }
    }
}

/// Another client deletes the context that one is being moved into. A person is told so once, by its name, and chooses
/// another.
#[test]
fn a_move_into_a_context_that_is_gone_says_which_one_once_and_chooses_it_no_more() {
    let mut window = at(TAPES);
    begin(&mut window, Task::MoveContext);
    let choose = Command::ChooseParent(id(TOUR));
    assert_eq!(window.app_mut().app.feed_mut().run(choose), Ok(()));
    rest(&mut window);
    assert_eq!(
        support::words(&window, Region::Chosen).unwrap(),
        "New parent: tour"
    );
    let held = &window.app_mut().app.feed_mut().answer.held;
    held.delete(&numbered(TOUR), 0).unwrap();
    go_to(&mut window, &CONFIRM);
    let mut heard = Announced::default();
    heard.hear(&window);
    window.press(Key::Enter, Modifiers::NONE);
    heard.said.clear();
    for _ in 0..5 {
        window.frame();
        heard.hear(&window);
    }
    let gone = "tour is gone: it was deleted.";
    assert_eq!(heard.said, [gone]);
    assert_eq!(support::words(&window, Region::Trouble).unwrap(), gone);
    assert_eq!(
        support::words(&window, Region::Chosen).unwrap(),
        "New parent: none chosen"
    );
    assert!(support::heard(&window, &CONFIRM).unwrap().disabled);
    let choose = Command::ChooseParent(id(SHARE));
    assert_eq!(window.app_mut().app.feed_mut().run(choose), Ok(()));
    rest(&mut window);
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    assert!(state(&window).dialog().is_none());
    assert_eq!(parent(&mut window, TAPES), Some(numbered(SHARE)));
}
