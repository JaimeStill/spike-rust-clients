//! The page the screen declares, over every state the made-up service has: each part of it once, in the state's order,
//! and nothing twice or left out. And in a few states what a person hears in a part, in order, what is only said with it.

use crate::client::{Client, Id, Open, Options, Region, Shown, Since, shipped};
use crate::contexts::{DEEP, Stock, name_of};
use crate::copying::Copy;
use crate::item::{Held, Shows};
use crate::keeping::{Keeping, Made};
use crate::paper::Paper;
use crate::rules::Ruling;
use crate::search::{Texts, Went};
use crate::session::{self, Talk};
use crate::signals::Relay;
use crate::stages::Ingest;
use crate::tape::{Tape, WIDE as WIDE_PICTURE};
use crate::upload::Adding;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{MessageId, SessionId};
use mikoshi_domain::signals::LaneKind;
use mikoshi_fixture::chat::{numbered, session as listed};
use mikoshi_state::area::Area;
use mikoshi_state::command::{Command as Asked, Task};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::drafts::UnsentId;
use mikoshi_state::focus::{Act, Focus, InDetails, InDialog, InPane, InView, Part};
use mikoshi_state::location::Location;
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::request::{Answer, Covered, Request};
use mikoshi_state::settings::{Layout, Setting, Settings};
use mikoshi_state::state::State;
use mikoshi_state::view::{Lead, View};
use native_core::error::Error as ServiceError;
use native_core::page::Page;
use native_frame::App as _;
use std::collections::HashSet;

/// The region that a part of the page is.
fn region(part: Part) -> Region {
    match part {
        Part::Header => Region::Header,
        Part::Notices => Region::Notices,
        Part::Areas => Region::Areas,
        Part::Pane => Region::Pane,
        // No layout says yet that it shows both areas, so that part is never there.
        Part::View | Part::Chat => Region::View,
        Part::Details => Region::Details,
        Part::Dialog => Region::Dialog,
    }
}

/// What the screen calls a control of the state's.
fn named(at: &Focus) -> Option<Id> {
    Some(match at {
        Focus::Chat(_) | Focus::Elsewhere => return None,
        Focus::Header(at) => Id::Header(*at),
        Focus::Area(at) => Id::Area(*at),
        Focus::Pane(at) => Id::Pane(*at),
        Focus::View(at) => Id::View(at.clone()),
        Focus::Details(at) => Id::Details(*at),
        Focus::Dialog(at) => Id::Dialog(at.clone()),
        Focus::Notices(at) => Id::Notice(at.clone()),
    })
}

/// Holds the page to the state, and returns which kinds of its parts it has.
fn hold(client: &Client, told: &str) -> Vec<Kind> {
    let state = client.state();
    let ids = client.page().ids();
    let mut seen = HashSet::new();
    let twice: Vec<_> = ids.iter().filter(|(_, id)| !seen.insert(id)).collect();
    assert!(twice.is_empty(), "{told}: declared twice: {twice:?}");

    let is_there = |part: &Part| {
        let is_open = *part == Part::Notices && state.shows_notices();
        is_open || !state.order_in(*part).is_empty()
    };
    let parts: Vec<Part> = Part::ALL.into_iter().filter(is_there).collect();
    let is_part = |region: &Region| Part::ALL.iter().any(|part| self::region(*part) == *region);
    let declared = ids.iter().filter_map(|(deep, id)| match id {
        Id::Region(region) if is_part(region) => Some((*deep, *region)),
        _ => None,
    });
    let declared: Vec<_> = declared.collect();
    let wanted: Vec<_> = parts.iter().map(|part| (0, region(*part))).collect();
    assert_eq!(declared, wanted, "{told}: the parts");

    let order: Vec<Id> = state.order().iter().filter_map(named).collect();
    let wanted: HashSet<&Id> = order.iter().collect();
    let declared = ids
        .iter()
        .map(|(_, id)| id)
        .filter(|id| wanted.contains(id));
    let declared: Vec<&Id> = declared.collect();
    let order: Vec<&Id> = order.iter().collect();
    assert_eq!(declared, order, "{told}: the state's controls");
    parts.into_iter().map(|part| kind(state, part)).collect()
}

/// A kind of what a person can meet: a part of the page, and for the main view and a dialog which one it is.
type Kind = (Part, &'static str);

/// Which one of its kinds a part is now. A new view or dialog is named here before this builds.
fn kind(state: &State, part: Part) -> Kind {
    let name = match part {
        Part::Pane if state.pane_has_chats() => "the chats",
        Part::Header | Part::Notices | Part::Areas | Part::Pane | Part::Details | Part::Chat => "",
        Part::View => match state.view() {
            View::Context(_) => "a context's items",
            View::Item(_) => "an item",
            View::Search(_) => "a search",
            View::Sessions(_) => "the sessions",
            View::Session(_) => "a session",
            View::Signals(_) => "the signals",
            View::Chats => "the chats of every context",
            View::Unknown(_) => "where nothing lives",
        },
        Part::Dialog => match state.dialog() {
            None => "none",
            Some(Dialog::Help) => "the keys",
            Some(Dialog::Settings) => "the settings",
            Some(Dialog::Upload { .. }) => "adding files",
            Some(Dialog::Citations { .. }) => "what is cited",
            Some(Dialog::Events) => "the events",
            Some(Dialog::Answers { .. }) => "the answers",
            Some(Dialog::CreateContext { .. }) => "a new context",
            Some(Dialog::RenameContext { .. } | Dialog::RenameChat { .. }) => "renaming",
            Some(Dialog::MoveContext { .. }) => "moving",
            Some(Dialog::LookWithin { .. }) => "a context for the chats",
            Some(Dialog::Delete(_)) => "deleting",
            Some(Dialog::Rules { .. }) => "tool rules",
            Some(Dialog::FilterSearch { .. }) => "a search's filters",
        },
    };
    (part, name)
}

/// The kinds that no case of the table of what is heard has, each with why.
const UNHEARD: [(Kind, &str); 5] = [
    ((Part::Header, ""), "carried: issue 155"),
    ((Part::Notices, ""), "carried: issue 155"),
    ((Part::Dialog, "renaming"), "carried: issue 155"),
    ((Part::Dialog, "a search's filters"), "carried: issue 155"),
    ((Part::Dialog, "what is cited"), "carried: issue 155"),
];

/// What opens over a state.
fn overlays() -> Vec<Asked> {
    let tasks = [
        Task::CreateContext,
        Task::RenameContext,
        Task::MoveContext,
        Task::DeleteContext,
        Task::DeleteItem,
        Task::FilterSearch,
        Task::LookWithin,
        Task::Upload,
        Task::EditRules,
        Task::Citations,
        Task::Answers,
        Task::Events,
    ];
    let mut overlays = vec![
        Asked::ToggleNotices,
        Asked::ToggleContexts,
        Asked::ToggleDetails,
        Asked::ShowHelp,
        Asked::ShowSettings,
    ];
    overlays.extend(tasks.map(Asked::Begin));
    overlays
}

fn hold_all(options: &[Options]) {
    let mut found = Vec::new();
    for options in options {
        let mut client = Client::new(options.clone(), shipped(), "none");
        let told = format!("{options:?}");
        found.extend(hold(&client, &told));
        client.ask(Asked::Close);
        for overlay in overlays() {
            client.ask(overlay.clone());
            found.extend(hold(&client, &format!("{told}, then {overlay:?}")));
            // What stands beside the view is no layer, and only the same again brings it back.
            client.ask(match overlay {
                Asked::ToggleContexts | Asked::ToggleDetails => overlay,
                _ => Asked::Close,
            });
        }
    }
    let missing = Part::ALL
        .iter()
        // No layout has it yet. The first that does takes this away.
        .filter(|part| **part != Part::Chat)
        .find(|part| !found.iter().any(|(it, _)| it == *part));
    assert_eq!(missing, None, "no state has it");
    let cases = cases();
    let heard = cases.iter().map(|case| kind(case.1.state(), case.2));
    let heard: Vec<Kind> = heard.collect();
    let exempt = UNHEARD.map(|it| it.0);
    let is_held = |kind: &Kind| heard.contains(kind) || exempt.contains(kind);
    let unheard = found.iter().find(|kind| !is_held(kind));
    assert_eq!(
        unheard, None,
        "the table of what is heard has no case of it"
    );
    let stale = exempt.iter().find(|kind| heard.contains(kind));
    assert_eq!(stale, None, "it has a case, and is no exemption");
}

/// The same in every layout, as wide and as narrow as a window can be.
fn everywhere(options: Options) -> impl Iterator<Item = Options> {
    let layouts = Layout::ALL
        .iter()
        .flat_map(|it| [(*it, true), (*it, false)]);
    layouts.map(move |(layout, is_wide)| Options {
        is_wide,
        settings: options.settings.clone().with(Setting::Layout(layout)),
        ..options.clone()
    })
}

#[test]
fn whatever_is_open_the_page_has_each_part_and_each_control_once_in_the_states_order() {
    let long = [
        Shows::Beginning,
        Shows::Reading,
        Shows::Failed,
        Shows::TooLong,
    ];
    let held = [
        Held::Markdown,
        Held::Details,
        Held::Json,
        Held::Picture,
        Held::Pdf(Paper::Drawn),
        Held::Pdf(Paper::Slow),
        Held::Pdf(Paper::Locked),
        Held::Pdf(Paper::Large),
        Held::Unshown,
        Held::Word(None),
        Held::Word(Some(Ingest::Processing)),
        Held::Word(Some(Ingest::Failed)),
        Held::Copied(Copy::of("copy-coming").unwrap()),
        Held::Copied(Copy::of("picture-copy-failed").unwrap()),
        Held::Copied(Copy::of("pdf-copy-taken").unwrap()),
        Held::Strange,
        Held::Film(Tape::Unasked, WIDE_PICTURE),
        Held::Unread,
        Held::Analysis(Made::Answer),
        Held::Analysis(Made::Extraction),
        Held::Analysis(Made::Bound),
        Held::Analysis(Made::Gone),
        Held::Analysis(Made::Unreadable),
    ];
    let went = [
        Went::Unasked,
        Went::Found(Texts::Dozen),
        Went::Nothing,
        Went::Refused,
        Went::Reading,
    ];
    let mut opens = vec![
        Open::Nothing,
        Open::Found(Texts::Passage),
        Open::Found(Texts::Record),
        Open::Drawer,
        Open::Query,
        Open::Refused,
        Open::Move,
        Open::Delete,
        Open::CutOff,
        Open::Chats,
        Open::AllChats,
        Open::Unsent,
        Open::Gone,
        Open::Barred,
        Open::Kept,
        Open::Renamed(Since::Nothing),
        Open::Renamed(Since::Failed),
        Open::Renamed(Since::Overtaken),
        Open::Upload(Adding::Listed),
        Open::Upload(Adding::Going),
        Open::Upload(Adding::Stuck),
        Open::Rules(Ruling::Some),
        Open::Rules(Ruling::Nothing),
        Open::Rules(Ruling::Reading),
        Open::Rules(Ruling::Failed),
        Open::Rules(Ruling::Removed),
        Open::Rules(Ruling::Written),
        Open::Rules(Ruling::Outdone),
        Open::Rules(Ruling::Refused),
        Open::Answers(Keeping::Nothing),
        Open::Answers(Keeping::Saving),
        Open::Answers(Keeping::Saved),
        Open::Answers(Keeping::Six),
        Open::Answers(Keeping::Refused),
        Open::Answers(Keeping::Doubt),
    ];
    opens.extend(held.into_iter().chain(long.map(Held::Long)).map(Open::Item));
    opens.extend(went.map(Open::Search));
    opens.extend(went.map(Open::Filters));
    let options = opens.into_iter().map(|open| Options {
        open,
        ..Options::default()
    });
    hold_all(&options.flat_map(everywhere).collect::<Vec<_>>());
}

#[test]
fn wherever_it_is_and_however_the_service_answers_so_it_has() {
    let deep = name_of(DEEP).map_or(Location::HOME, Location::Context);
    let sessions = deep.context().map(Location::Sessions);
    let places = [
        Some(Location::HOME),
        Some(deep),
        sessions,
        session::location(),
        // The service never says what it is.
        Held::location(),
        Some(Location::Signals),
        Some(Location::Chats),
        Some(Location::read("/nowhere/at/all")),
    ];
    let services = [
        (Stock::Some, Talk::Some),
        (Stock::Deep, Talk::Working),
        (Stock::Some, Talk::Failing),
        (Stock::Some, Talk::Asking),
        (Stock::Some, Talk::Reaching),
        (Stock::Some, Talk::Agents),
        (Stock::Some, Talk::Strange),
        (Stock::Empty, Talk::Empty),
        (Stock::Silent, Talk::Silent),
        (Stock::Broken, Talk::Broken),
    ];
    let options = places.into_iter().flatten().flat_map(|location| {
        services.map(|(stock, talk)| Options {
            stock,
            talk,
            location: location.clone(),
            ..Options::default()
        })
    });
    hold_all(&options.flat_map(everywhere).collect::<Vec<_>>());
}

/// What a person hears in a part of the page, in order, by id: every region in it, which is all that is only said, and of
/// its controls those that `wanted` names, which are where the regions stand by.
fn heard(client: &Client, part: Part, wanted: &[Id]) -> Vec<Id> {
    let ids = client.page().ids().into_iter();
    let from = ids.skip_while(|(_, id)| *id != Id::Region(region(part)));
    let own = from
        .enumerate()
        .take_while(|(at, (deep, _))| *at == 0 || *deep > 0);
    let ids = own.map(|(_, (_, id))| id);
    ids.filter(|id| matches!(id, Id::Region(_)) || wanted.contains(id))
        .collect()
}

fn opened(options: Options) -> Client {
    Client::new(options, shipped(), "none")
}

fn open(open: Open) -> Client {
    opened(Options {
        open,
        ..Options::default()
    })
}

fn talking(talk: Talk) -> Client {
    opened(Options {
        talk,
        ..Options::default()
    })
}

fn open_talking(open: Open, talk: Talk) -> Client {
    opened(Options {
        open,
        talk,
        ..Options::default()
    })
}

/// In the layout that has a way to each area.
fn placed(open: Open, is_wide: bool) -> Client {
    let mut client = opened(Options {
        open,
        is_wide,
        settings: Settings::default().with(Setting::Layout(Layout::Places)),
        ..Options::default()
    });
    // The chats are asked for once the screen has told what the layout has, and answered by the next that is asked.
    client.ask(Asked::Close);
    client
}

fn at(location: Option<Location>) -> Client {
    opened(Options {
        location: location.unwrap_or(Location::HOME),
        ..Options::default()
    })
}

/// The same, read again from a service that answers so.
fn read_again(location: Option<Location>, answer: fn(&Request) -> Option<Answer>) -> Client {
    let mut client = at(location);
    let state = client.fixture();
    assert_eq!(state.run(Asked::Reload), Ok(()));
    state.settle_with(answer);
    client
}

fn page_of<T>(items: Vec<T>, more: bool) -> Page<T> {
    Page {
        size: 20,
        more,
        next: more.then(|| "after".to_owned()),
        page: Some(1),
        total: Some(items.len() as u64),
        items,
    }
}

fn no_items(request: &Request) -> Option<Answer> {
    let is_it = matches!(request, Request::Covered(..));
    is_it.then(|| {
        Answer::Covered(Ok(Covered {
            page: page_of(Vec::new(), false),
            below: Vec::new(),
        }))
    })
}

fn a_session(request: &Request) -> Option<Answer> {
    let Request::Sessions(..) = request else {
        return None;
    };
    let row = serde_json::from_str(&listed(&numbered(1))).ok()?;
    Some(Answer::Sessions(Ok(page_of(vec![Ok(row)], true))))
}

fn no_answer(request: &Request) -> Option<Answer> {
    Some(request.failed(Error::Service(ServiceError::Timeout)))
}

/// The order is the one that the client had before each part said its own (3d8b930), whether or not it is the best one: where
/// it isn't, the case names the issue. Three things are newer: the dialog that uploads, a list with nothing in it, which
/// says so before what turns its pages, and a session with nothing to show, which has no conversation. What a case expects is every region of the part, so one said twice, or left out, or
/// said where it wasn't, fails too.
#[test]
fn what_is_said_is_heard_where_it_belongs_among_the_controls() {
    let mut wrong = Vec::new();
    for (told, client, part, mut wanted) in cases() {
        // The name of an item and of a chat stands with its actions, beneath the tabs.
        let is_named = matches!(client.state().view(), View::Item(_) | View::Session(_));
        if is_named && let Some(at) = wanted.iter().position(|it| *it == Id::View(InView::Top)) {
            wanted[at..=at + 3].rotate_left(1);
        }
        let heard = heard(&client, part, &wanted);
        if heard != wanted {
            wrong.push(format!("{told}:\n  heard  {heard:?}\n  wanted {wanted:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What each case is called, its state, the part of the page it is about, and what is heard there.
type Case = (&'static str, Client, Part, Vec<Id>);

fn cases() -> Vec<Case> {
    use InView::{Chat, Context, Filters, Message, OpenCopy, Reload, Save, Send, Top};
    use Region as Said;
    let said = Id::Region;
    let view = Id::View;
    let dialog = Id::Dialog;
    let pane = Id::Pane;
    // Each view of a context begins so.
    let head = || {
        let tabs = [Context, Chat].map(view);
        let top = [said(Said::View), view(Top), said(Said::Path)];
        top.into_iter().chain(tabs)
    };
    let within = |rest: Vec<Id>| -> Vec<Id> { head().chain(rest).collect() };
    // The same while the service can't be reached.
    let cut_off = |rest: Vec<Id>| {
        let mut ids = within(rest);
        ids.insert(1, said(Said::Unreachable));
        ids
    };
    let unsent = open(Open::Unsent);
    let unsent_ids: Vec<_> = unsent.state().unsent().map(|it| it.id()).collect();
    assert_eq!(unsent_ids.len(), 2);
    let lying = |ids: &[UnsentId], acts: &[Act]| -> Vec<Id> {
        let of = |id: &UnsentId| {
            let id = *id;
            let acts = acts.iter().map(move |act| view(InView::Unsent(id, *act)));
            [said(Said::Unsent(id))].into_iter().chain(acts)
        };
        ids.iter().flat_map(of).collect()
    };
    let asking = [Open::Chosen, Open::Side].map(|it| open_talking(it, Talk::Asking));
    let call = |at: usize, then: fn(CallNumber) -> InView| {
        // The last is the sub-agent's.
        let chat = asking[at / 2].state().shown_chat();
        let id = session::ASKS[at].parse().ok();
        let ask = chat.and_then(|chat| chat.number(chat.waits_with(id?)?));
        let ask = ask.unwrap_or_else(|| panic!("it waits"));
        let begins = [Said::Ask(ask), Said::Asked(ask)].map(said);
        let mut ids: Vec<Id> = begins.into_iter().collect();
        ids.extend([InView::Always(ask), then(ask)].map(view));
        ids.push(said(Said::AskedPart(
            ask,
            mikoshi_screens::screen::AskedPart::Line,
        )));
        ids.extend([InView::Approve(ask), InView::Deny(ask)].map(view));
        ids
    };
    let queued = [41, 42].map(|number| {
        let id = format!("00000000-0000-0000-0000-{number:012}").parse::<MessageId>();
        id.unwrap_or_else(|_| panic!("an id"))
    });
    let facts = || (0..5).map(|at| said(Said::Fact(at)));
    let context = session::location().and_then(|it| it.context());
    let sessions = context.map(Location::Sessions);
    let items = context.map(Location::Context);
    let first = "00000000-0000-0000-0001-000000000000".parse();
    let first = first.map(InView::Item).unwrap_or(Top);
    let listed = numbered(1).parse().map(InView::Session).unwrap_or(Top);

    // The dialog that uploads begins so.
    let adding = |rest: Vec<Id>| -> Vec<Id> {
        let begins = [
            said(Said::Dialog),
            dialog(InDialog::Close),
            said(Said::Body),
            said(Said::Subject),
            said(Said::Targets),
            said(Said::Drop),
            dialog(InDialog::Choose),
        ];
        begins.into_iter().chain(rest).collect()
    };
    let waiting = open(Open::Upload(Adding::Listed));
    let files = waiting.state().files_listed().map(|it| it.files());
    let files = files.into_iter().flatten().map(|it| it.id());
    let files = files.flat_map(|id| [said(Said::Waiting(id)), dialog(InDialog::LeaveOut(id))]);
    let refused = [said(Said::NotTaken), dialog(InDialog::ClearRefused)];
    let foot = || [said(Said::Chosen), dialog(InDialog::Confirm)];
    let listing = [said(Said::Listing), dialog(InDialog::LeaveAllOut)];
    let refused = refused.into_iter().chain(listing);
    let waiting_said: Vec<Id> = refused.chain(files).chain(foot()).collect();
    assert_eq!(waiting_said.len(), 18, "six files");
    let going = open(Open::Upload(Adding::Going));
    let mut ids: Vec<_> = going.state().uploads().iter().map(|it| it.id()).collect();
    assert_eq!(ids.len(), 5);
    // One failed, two aren't over, and two are.
    ids = [1, 4, 0, 3, 2].map(|it| ids[it]).to_vec();
    let rows = ids
        .into_iter()
        .flat_map(|id| [said(Said::Upload(id)), dialog(InDialog::Cancel(id))]);
    let going_said: Vec<Id> = [said(Said::Tally)]
        .into_iter()
        .chain(rows)
        .chain(foot())
        .collect();

    // The dialog of tool rules begins so.
    let ruling = |rest: Vec<Id>| -> Vec<Id> {
        let begins = [
            said(Said::Dialog),
            dialog(InDialog::Close),
            said(Said::Body),
            said(Said::Subject),
        ];
        begins.into_iter().chain(rest).collect()
    };
    let rule = |number: u64| {
        let id = format!("00000000-0000-0000-0002-{number:012}").parse();
        id.unwrap_or_else(|error| panic!("{error}"))
    };
    let own = (1..=4).flat_map(|it| {
        let remove = dialog(InDialog::RemoveRule(rule(it)));
        [said(Said::Rule(rule(it))), remove]
    });
    let from = |it: u64| name_of(it).map_or(said(Said::View), |it| said(Said::RulesFrom(it)));
    let inherited = [
        said(Said::InheritedRules),
        from(1),
        said(Said::Rule(rule(5))),
        said(Said::Rule(rule(6))),
        from(0),
        said(Said::Rule(rule(7))),
    ];
    let form = || {
        [
            said(Said::Decides),
            said(Said::NewRule),
            dialog(InDialog::Tool),
            dialog(InDialog::Effect),
        ]
    };
    let ruled = |foot: &[Id]| {
        let lists = [said(Said::OwnRules)].into_iter().chain(own.clone());
        let lists = lists.chain(inherited.clone()).chain(form());
        ruling(lists.chain(foot.iter().cloned()).collect())
    };
    let confirm = || dialog(InDialog::Confirm);
    let mut ruled_old = ruled(&[]);
    let why = [said(Said::Unruled), dialog(InDialog::Reload)];
    ruled_old.splice(4..4, why);
    let none = [
        said(Said::OwnRules),
        said(Said::NoOwnRules),
        said(Said::InheritedRules),
        said(Said::NoInheritedRules),
    ];
    let none = none.into_iter().chain(form()).chain([confirm()]).collect();

    // The answers to save, each with its rows, of which some have more to say.
    let answers = |keeping| {
        opened(Options {
            open: Open::Answers(keeping),
            talk: Talk::Long,
            ..Options::default()
        })
    };
    let saving = |saved: &[u32], trouble: Option<u32>| -> Vec<Id> {
        let begins = [
            said(Said::Dialog),
            dialog(InDialog::Close),
            said(Said::Body),
        ];
        let rows = (1..=3).flat_map(|seq| {
            let mut row = vec![said(Said::Answer(seq))];
            row.extend(if saved.contains(&seq) {
                [said(Said::SavedAs(seq)), dialog(InDialog::SavedAs(seq))].to_vec()
            } else {
                [dialog(InDialog::AnswerName(seq))].to_vec()
            });
            row.push(dialog(InDialog::Answer(seq)));
            row.extend((trouble == Some(seq)).then(|| said(Said::Trouble)));
            row
        });
        begins.into_iter().chain(rows).collect()
    };
    // Of where an analysis came from each row's name, and what of it is no more than said, in place.
    let origin = |row, at| said(Said::OriginRow(row, at));
    let lead = |it| view(InView::Origin(it));
    let came_from = [
        said(Said::Origin),
        origin(0, 0),
        origin(1, 0),
        lead(Lead::Context),
        origin(2, 0),
        lead(Lead::Target),
        origin(3, 0),
        lead(Lead::Session),
        origin(4, 0),
        lead(Lead::Subagent),
        origin(5, 0),
        origin(6, 0),
        origin(7, 0),
        view(InView::Prompt),
        origin(8, 0),
        origin(9, 0),
        lead(Lead::Continues),
        origin(10, 0),
        lead(Lead::Cited(0, 0)),
        origin(10, 1),
        lead(Lead::Cited(0, 1)),
        origin(10, 2),
        origin(10, 3),
        lead(Lead::Cited(1, 0)),
        origin(10, 4),
    ];

    let renamed: Vec<Id> = {
        let mut ids: Vec<Id> = head().chain([said(Said::Conversation)]).collect();
        // Over the heading, as it is drawn.
        ids.splice(1..1, [said(Said::Altered), view(InView::Undo)]);
        ids
    };
    let lanes = {
        use LaneKind::{BatchCommit, Docinfer, Docproc, ModelCalls, Queue, Relay};
        [Queue, Docproc, Docinfer, ModelCalls, BatchCommit, Relay]
    };

    let own = numbered(1).parse::<SessionId>();
    let own = own.unwrap_or_else(|error| panic!("{error}"));
    let mut within_which = placed(Open::AllChats, true);
    within_which.ask(Asked::Begin(Task::LookWithin));

    vec![
        (
            "the ways to the areas",
            placed(Open::Nothing, true),
            Part::Areas,
            vec![
                said(Said::Areas),
                Id::Area(Area::Files),
                Id::Area(Area::Chats),
            ],
        ),
        (
            "the chats beside one of them",
            placed(Open::Nothing, true),
            Part::Pane,
            vec![
                said(Said::Pane),
                pane(InPane::FindChat),
                pane(InPane::NewChat),
                pane(InPane::ChatsWithin),
                said(Said::Chats),
                pane(InPane::Chat(own)),
            ],
        ),
        (
            "the chats, where none shows beside them",
            placed(Open::AllChats, true),
            Part::View,
            vec![said(Said::View), view(Top), said(Said::ChooseChat)],
        ),
        (
            "the chats in a narrow window",
            placed(Open::AllChats, false),
            Part::View,
            vec![
                said(Said::View),
                view(Top),
                view(InView::FindChat),
                view(InView::NewChat),
                view(InView::ChatsWithin),
                said(Said::Chats),
                view(InView::Session(own)),
            ],
        ),
        (
            "a context to choose, whose chats show then",
            within_which,
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::Subject),
                said(Said::Targets),
            ],
        ),
        (
            "answers to save",
            answers(Keeping::Nothing),
            Part::Dialog,
            saving(&[], None),
        ),
        (
            "answers of which two are saved",
            answers(Keeping::Saved),
            Part::Dialog,
            saving(&[1, 2], None),
        ),
        (
            "an answer that wasn't saved",
            answers(Keeping::Refused),
            Part::Dialog,
            saving(&[], Some(2)),
        ),
        (
            "an analysis, and where it came from",
            open(Open::Item(Held::Analysis(Made::Bound))),
            Part::View,
            within(
                [view(Save), view(InView::Details), view(InView::Delete)]
                    .into_iter()
                    .chain([said(Said::Unwhole), said(Said::Listed)])
                    .chain([said(Said::Conversation)])
                    .chain(came_from)
                    .collect(),
            ),
        ),
        (
            "tool rules, before one is written",
            open(Open::Rules(Ruling::Some)),
            Part::Dialog,
            ruled(&[confirm()]),
        ),
        (
            "a tool rule that is written",
            open(Open::Rules(Ruling::Written)),
            Part::Dialog,
            ruled(&[said(Said::Targets), said(Said::Chosen), confirm()]),
        ),
        (
            "a tool rule that was refused",
            open(Open::Rules(Ruling::Refused)),
            Part::Dialog,
            ruled(&[
                said(Said::Targets),
                said(Said::Trouble),
                said(Said::Chosen),
                confirm(),
            ]),
        ),
        (
            "a tool rule that another decides in place of",
            open(Open::Rules(Ruling::Outdone)),
            Part::Dialog,
            ruled(&[said(Said::Chosen), confirm()]),
        ),
        (
            "tool rules of which one was removed",
            open(Open::Rules(Ruling::Removed)),
            Part::Dialog,
            ruled(&[said(Said::LastRule), confirm()]),
        ),
        (
            "no tool rules",
            open(Open::Rules(Ruling::Nothing)),
            Part::Dialog,
            ruling(none),
        ),
        (
            "tool rules that are read still",
            open(Open::Rules(Ruling::Reading)),
            Part::Dialog,
            ruling(vec![said(Said::ReadingRules)]),
        ),
        (
            "tool rules that can't be read",
            open(Open::Rules(Ruling::Failed)),
            Part::Dialog,
            ruling(vec![said(Said::Unruled), dialog(InDialog::Reload)]),
        ),
        (
            "tool rules that couldn't be read again",
            open(Open::Rules(Ruling::Old)),
            Part::Dialog,
            ruled_old,
        ),
        (
            "the signals, while they come",
            open(Open::Signals(Relay::Retried)),
            Part::View,
            [
                said(Said::View),
                view(Top),
                view(InView::Events),
                view(InView::Job),
            ]
            .into_iter()
            .chain(
                [
                    Said::Reading,
                    Said::Counted,
                    Said::File,
                    Said::Queue,
                    Said::Retries,
                ]
                .map(said),
            )
            .chain([said(Said::Lanes)])
            .chain(lanes.map(|it| said(Said::Lane(it))))
            .collect(),
        ),
        (
            "signals whose read broke down",
            open(Open::Signals(Relay::Ended)),
            Part::View,
            [
                said(Said::View),
                view(Top),
                view(InView::Events),
                view(InView::Job),
                said(Said::Reading),
                said(Said::Counted),
                view(Reload),
            ]
            .into_iter()
            .chain([Said::File, Said::Queue, Said::Retries, Said::Lanes].map(said))
            .chain(lanes.map(|it| said(Said::Lane(it))))
            .collect(),
        ),
        (
            "the events",
            open(Open::Events(Relay::Retried)),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::EventsRead),
            ],
        ),
        (
            "no events",
            open(Open::Events(Relay::Quiet)),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::NoEvents),
                said(Said::EventsRead),
            ],
        ),
        (
            "a session whose answer failed",
            talking(Talk::Failing),
            Part::View,
            within(vec![
                view(InView::Answers),
                said(Said::Conversation),
                said(Said::Standing),
                said(Said::Failure),
                view(Message),
                view(Send),
            ]),
        ),
        (
            "a session that is answered",
            talking(Talk::Working),
            Part::View,
            within(vec![
                said(Said::Conversation),
                said(Said::Standing),
                view(Message),
                view(InView::Stop),
            ]),
        ),
        (
            "a session with nothing in it",
            talking(Talk::Empty),
            Part::View,
            within(vec![
                said(Said::Conversation),
                said(Said::Empty),
                view(Message),
            ]),
        ),
        (
            "the sessions",
            read_again(sessions.clone(), a_session),
            Part::View,
            within(vec![
                view(Message),
                view(Send),
                said(Said::Sessions),
                said(Said::Listed),
                view(listed),
                view(InView::Older),
            ]),
        ),
        (
            "sessions that can't be read",
            read_again(sessions, no_answer),
            Part::View,
            cut_off(vec![
                view(Message),
                said(Said::Sessions),
                said(Said::Unlisted),
                view(Reload),
            ]),
        ),
        (
            "calls that wait for a person, and messages that wait for those",
            open_talking(Open::Chosen, Talk::Asking),
            Part::View,
            within(
                [said(Said::Conversation), said(Said::Decisions)]
                    .into_iter()
                    .chain(call(0, InView::AddNote))
                    .chain(call(1, InView::Note))
                    .chain([
                        said(Said::Count),
                        said(Said::Standing),
                        said(Said::Beside),
                        said(Said::Queued(queued[0])),
                        said(Said::Queued(queued[1])),
                        view(Message),
                    ])
                    .collect(),
            ),
        ),
        (
            "a sub-agent's call that waits",
            open_talking(Open::Side, Talk::Asking),
            Part::View,
            within(
                [said(Said::Conversation), said(Said::Decisions)]
                    .into_iter()
                    .chain(call(2, InView::AddNote))
                    .chain([
                        said(Said::Count),
                        view(InView::Undecided),
                        said(Said::Standing),
                        said(Said::Beside),
                        said(Said::Queued(queued[0])),
                        said(Said::Queued(queued[1])),
                        view(Message),
                    ])
                    .collect(),
            ),
        ),
        (
            "a session with sub-agents to choose from",
            talking(Talk::Agents),
            Part::View,
            within(vec![
                view(InView::Agent),
                said(Said::Conversation),
                view(Message),
            ]),
        ),
        (
            "a sub-agent that ended as it was written to",
            open_talking(Open::Agent(Shown::Ended), Talk::Agents),
            Part::View,
            within(vec![
                view(InView::Agent),
                said(Said::Conversation),
                said(Said::EndedSide),
                view(Message),
            ]),
        ),
        (
            "a sub-agent whose side isn't read",
            open_talking(Open::Agent(Shown::Unread), Talk::Agents),
            Part::View,
            within(vec![
                view(InView::Agent),
                said(Said::ReadingSide),
                view(Message),
            ]),
        ),
        (
            "a sub-agent whose side couldn't be read",
            open_talking(Open::Agent(Shown::Lost), Talk::Agents),
            Part::View,
            within(vec![
                view(InView::Reload),
                view(InView::Agent),
                said(Said::EndedSide),
                said(Said::Failure),
                view(Message),
            ]),
        ),
        (
            "a sub-agent that there is not",
            open_talking(Open::Agent(Shown::Nobody), Talk::Agents),
            Part::View,
            within(vec![
                view(InView::Agent),
                said(Said::Conversation),
                said(Said::Empty),
                view(Message),
            ]),
        ),
        (
            "messages that weren't sent",
            unsent,
            Part::View,
            within(
                [
                    view(InView::Answers),
                    said(Said::Conversation),
                    said(Said::Beside),
                ]
                .into_iter()
                .chain(lying(&unsent_ids, &[Act::Again, Act::Edit, Act::Discard]))
                .chain([view(Message), view(Send)])
                .collect(),
            ),
        ),
        (
            "a message whose context is gone",
            open(Open::CutOff),
            Part::View,
            within(vec![
                view(Message),
                said(Said::Failure),
                said(Said::Sessions),
                said(Said::Unlisted),
                view(Reload),
            ]),
        ),
        (
            "a context's items",
            at(items.clone()),
            Part::View,
            within(vec![
                said(Said::Standing),
                said(Said::Listed),
                view(first.clone()),
                view(InView::PageSize),
                view(InView::NextPage),
            ]),
        ),
        (
            "a context with none, which says so first",
            read_again(items.clone(), no_items),
            Part::View,
            within(vec![
                said(Said::Standing),
                view(InView::PageSize),
                view(InView::NextPage),
            ]),
        ),
        (
            "items that can't be read",
            read_again(items, no_answer),
            Part::View,
            cut_off(vec![
                said(Said::Unlisted),
                view(Reload),
                // As they were read before.
                said(Said::Listed),
                view(first),
                view(InView::PageSize),
            ]),
        ),
        (
            "a search by words alone, under filters",
            open(Open::Search(Went::Found(Texts::Dozen))),
            Part::View,
            within(vec![
                said(Said::Standing),
                view(Filters),
                said(Said::Summary),
                said(Said::Lexical),
                said(Said::Listed),
            ]),
        ),
        (
            "a search that was refused",
            open(Open::Search(Went::Refused)),
            Part::View,
            within(vec![
                said(Said::Unlisted),
                view(Filters),
                said(Said::Summary),
                view(Reload),
            ]),
        ),
        (
            "an item's details",
            open(Open::Item(Held::Details)),
            Part::Details,
            [
                said(Said::Details),
                Id::Details(InDetails::Tabs),
                Id::Details(InDetails::Close),
                said(Said::Panel),
            ]
            .into_iter()
            .chain(facts())
            .collect(),
        ),
        (
            "the beginning of a text",
            open(Open::Item(Held::Long(Shows::Beginning))),
            Part::View,
            within(
                [view(Save), view(InView::Details), view(InView::Delete)]
                    .into_iter()
                    .chain([said(Said::Unwhole), said(Said::Listed)])
                    .chain([
                        said(Said::Standing),
                        view(InView::Fetch),
                        said(Said::Conversation),
                        said(Said::Below),
                        view(InView::FetchBelow),
                    ])
                    .collect(),
            ),
        ),
        (
            "what can't be shown",
            open(Open::Item(Held::Unshown)),
            Part::View,
            within(
                [view(Save), view(InView::Details), view(InView::Delete)]
                    .into_iter()
                    .chain([said(Said::Unwhole), said(Said::Listed)])
                    .chain([Said::Card, Said::CardHead, Said::CardMore].map(said))
                    .collect(),
            ),
        ),
        (
            "a file that couldn't be read again, whose card stays",
            open(Open::OldItem(Held::Unshown)),
            Part::View,
            within(
                [view(Save), view(InView::Details), view(InView::Delete)]
                    .into_iter()
                    .chain([said(Said::Unwhole), said(Said::Listed)])
                    .chain([Said::Card, Said::CardHead, Said::CardMore].map(said))
                    .chain([said(Said::Failure), view(Reload)])
                    .collect(),
            ),
        ),
        (
            "a text that couldn't be read again",
            open(Open::OldItem(Held::Long(Shows::Beginning))),
            Part::View,
            within(
                [view(Save), view(InView::Details), view(InView::Delete)]
                    .into_iter()
                    .chain([said(Said::Unwhole), said(Said::Listed)])
                    .chain([said(Said::Failure)])
                    .chain([view(Reload), view(InView::Fetch), said(Said::Conversation)])
                    .chain([said(Said::Below), view(InView::FetchBelow)])
                    .collect(),
            ),
        ),
        (
            "a picture",
            open(Open::Item(Held::Picture)),
            Part::View,
            within(
                [Save, InView::Details, OpenCopy, InView::Delete]
                    .map(view)
                    .into_iter()
                    .chain([said(Said::Unwhole), said(Said::Listed)])
                    .chain([said(Said::Picture)])
                    .collect(),
            ),
        ),
        (
            "where nothing lives",
            at(Some(Location::read("/nowhere/at/all"))),
            Part::View,
            vec![
                said(Said::View),
                view(Top),
                said(Said::Empty),
                view(InView::Home),
            ],
        ),
        (
            "the side pane",
            open(Open::Nothing),
            Part::Pane,
            vec![said(Said::Pane), said(Said::Contexts)],
        ),
        (
            "a context that was renamed",
            open(Open::Renamed(Since::Nothing)),
            Part::View,
            renamed,
        ),
        (
            "a context to move",
            open(Open::Move),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Top),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::Subject),
                said(Said::Targets),
                said(Said::Chosen),
                dialog(InDialog::Confirm),
            ],
        ),
        (
            "a context to delete",
            open(Open::Delete),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Top),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::Subject),
                said(Said::Costs),
                dialog(InDialog::Confirm),
            ],
        ),
        (
            "a place to add files",
            open(Open::Upload(Adding::Nothing)),
            Part::Dialog,
            adding(Vec::new()),
        ),
        (
            "files listed, and one not taken",
            waiting,
            Part::Dialog,
            adding(waiting_said),
        ),
        (
            "uploads in each state, of which one that failed is first",
            going,
            Part::Dialog,
            adding(going_said),
        ),
        (
            "a new context that was refused",
            open(Open::Refused),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::Subject),
                said(Said::Trouble),
                dialog(InDialog::Name),
                dialog(InDialog::Confirm),
            ],
        ),
        (
            "the settings",
            open(Open::Settings),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::Theme),
                dialog(InDialog::Palette),
                dialog(InDialog::Scheme),
                said(Said::Keyboard),
                dialog(InDialog::Shortcuts),
            ],
        ),
        (
            "the keys",
            open(Open::Help),
            Part::Dialog,
            vec![
                said(Said::Dialog),
                dialog(InDialog::Close),
                said(Said::Body),
                said(Said::Keys),
                said(Said::Note),
            ],
        ),
    ]
}
