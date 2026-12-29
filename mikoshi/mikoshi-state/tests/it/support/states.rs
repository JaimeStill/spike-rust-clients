//! A state of every kind there is, and the dice that pick a walk through them.

use std::num::NonZeroU64;

use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind as Shown;
use mikoshi_domain::filter::Op;
use mikoshi_domain::rules::Effect;
use mikoshi_domain::time::Zone;
use mikoshi_state::area::Areas;
use mikoshi_state::command::{
    Change, Choice, Command, Field, FilterEdit, Kind, ListRow, RuleEdit, Task,
};
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::handed::{Handed, NotTaken};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Request, Trouble};
use mikoshi_state::settings::{self, Setting};
use mikoshi_state::state::{Start, State};
use mikoshi_state::tree::TreeId;

use super::chat::{
    agent, ask_of, calls, chat_path, hear, here, number, paused, posts, quiet, say, text, took,
    waiting,
};
use super::files::{content, ingest, stages, uploads};
use super::{
    ANALYSIS, FAILED, PLAIN, PSYOPS, ROOT, SHARE, TOUR, VIEWS, World, context, gone, item, refusal,
    silence,
};

pub fn at(number: u32) -> String {
    format!("/contexts/{}", context(number))
}

pub fn of_item(number: u32) -> String {
    format!("{}/items/{}", at(PSYOPS), item(number))
}

pub fn run(state: &mut State, commands: impl IntoIterator<Item = Command>) {
    for command in commands {
        assert_eq!(state.run(command), Ok(()));
    }
}

/// The states of chat and of tool rules.
fn chats(world: &World) -> Vec<(&'static str, State)> {
    let list = format!("{}/chat", at(PSYOPS));
    let side = |session, agent| format!("{}?agent={agent}", chat_path(session));
    let write = |text: &str| Command::Write(Field::Message, text.to_owned());
    let mut written = world.open(&chat_path(quiet()));
    run(&mut written, [write("next")]);
    let mut sending = written.clone();
    run(&mut sending, [say(here(quiet()), "next"), write("more")]);
    let mut answering = sending.clone();
    let post = posts(&answering).remove(0);
    hear(
        &mut answering,
        &post,
        [Heard::Started, took(61, "next"), text(None, "well")],
    );
    let mut stopped = answering.clone();
    run(&mut stopped, [Command::Stop(quiet())]);
    let mut refused = sending.clone();
    let trouble = Trouble::Failed(refusal(422, "too long"));
    hear(&mut refused, &post, [Heard::Refused(trouble)]);
    let mut under_notices = answering.clone();
    run(&mut under_notices, [Command::ToggleNotices]);
    let mut under_dialog = answering.clone();
    run(&mut under_dialog, [Command::ShowHelp]);
    let [main, other] = calls();
    let choose = |call, choice| Command::Choose(waiting(), ask_of(call), choice);
    let mut half = world.open(&chat_path(waiting()));
    run(&mut half, [choose(main, Choice::Approve)]);
    let mut decided = world.open(&side(waiting(), paused()));
    let noted = number(&decided, other);
    run(
        &mut decided,
        [
            choose(main, Choice::Approve),
            choose(other, Choice::Always(true)),
            Command::AddNote(noted),
            Command::Write(Field::Note(noted), "no".into()),
        ],
    );
    let begin = |path: &str, task| {
        let mut state = world.open(path);
        world.run(&mut state, Command::Begin(task));
        state
    };
    let rules = begin(&at(PSYOPS), Task::EditRules);
    let mut ruled = rules.clone();
    let tool = RuleEdit::Tool("start_subagent".into());
    world.run(&mut ruled, Command::EditRule(tool));
    let allow = RuleEdit::Effect(Effect::Allow);
    world.run(&mut ruled, Command::EditRule(allow));
    let target = RuleEdit::Target(context(TOUR));
    world.run(&mut ruled, Command::EditRule(target));
    let mut new = world.open(&list);
    run(&mut new, [write("hi")]);
    vec![
        ("sessions", world.open(&list)),
        ("sessions, written", new),
        ("session", world.open(&chat_path(quiet()))),
        ("session, a sub-agent", world.open(&side(quiet(), agent()))),
        ("session, written", written),
        ("session, sending", sending),
        ("session, answering", answering),
        ("session, stopped", stopped),
        ("session, refused", refused),
        ("session, answering under notices", under_notices),
        ("session, answering under a dialog", under_dialog),
        ("session, waiting", world.open(&chat_path(waiting()))),
        ("session, half decided", half),
        ("session, decided", decided),
        ("answers, one saved", {
            let mut state = begin(&chat_path(quiet()), Task::Answers);
            let save = InDialog::Answer(2);
            let save = state.place(&Focus::Dialog(save)).kind.click().cloned();
            world.run(&mut state, save.unwrap().unwrap());
            state
        }),
        ("rules", rules),
        ("rules, filled in", ruled),
    ]
}

/// The states of uploads, of settings, and of what is in an item.
fn files(world: &World) -> Vec<(&'static str, State)> {
    let begin = |path: &str, command| {
        let mut state = world.open(path);
        world.run(&mut state, command);
        state
    };
    let upload = Command::Begin(Task::Upload);
    let shown = |number, preview| {
        let mut state = world.open(&of_item(number));
        let listen = content(&state).unwrap();
        hear(&mut state, &listen, [preview]);
        state
    };
    let large = Heard::Preview(Preview::Large(Shown::Image));
    let mut failing = shown(FAILED, large);
    let stages = stages(&failing).unwrap();
    hear(&mut failing, &stages, ingest());
    let mut saving = shown(PLAIN, Heard::Failed(silence()));
    let held = super::detail(item(PLAIN)).item;
    run(&mut saving, [Command::Save(Box::new(held), "a".into())]);
    let mut busy = world.open(&at(SHARE));
    uploads(&mut busy);
    let mut closed = busy.clone();
    run(&mut closed, [Command::ToggleNotices]);
    world.run(&mut busy, upload.clone());
    let mut quiet_keys = begin(
        "/",
        Command::Settings(settings::Command::Set(Setting::Shortcuts(false))),
    );
    run(&mut quiet_keys, [Command::ShowSettings]);
    vec![
        ("upload", begin(&at(PSYOPS), upload.clone())),
        ("upload, a query context", {
            let mut state = begin(&at(PSYOPS), upload);
            world.run(&mut state, Command::ReadMore(TreeId::Target, ROOT));
            run(&mut state, [Command::ChooseTarget(context(VIEWS))]);
            state
        }),
        ("upload, with files listed", {
            let mut state = begin(&at(SHARE), Command::Begin(Task::Upload));
            let handed = Handed::dropped(
                ["/one", "/two"].map(Into::into).into(),
                vec![NotTaken::new("three", "It is a folder")],
            );
            run(&mut state, [Command::Take(handed)]);
            state
        }),
        ("uploads", busy),
        ("uploads, closed", closed),
        ("settings", begin("/", Command::ShowSettings)),
        ("settings, no shortcuts", quiet_keys),
        ("item, large", failing),
        ("item, saving", saving),
        (
            "citations",
            begin(&chat_path(quiet()), Command::Begin(Task::Citations)),
        ),
        (
            "answers",
            begin(&chat_path(quiet()), Command::Begin(Task::Answers)),
        ),
        ("events", begin("/signals", Command::Begin(Task::Events))),
    ]
}

/// A state of each kind, by name.
pub fn states() -> Vec<(&'static str, State)> {
    let world = World::new();
    let search = format!("{}/search?q=a&route[eq]=audio&kind[null]=", at(SHARE));
    let drawer = |path: &str| {
        world.open_as(Start {
            location: Location::read(path),
            is_wide: false,
            ..Start::in_zone(Zone::UTC)
        })
    };
    let in_both = |location| {
        let mut state = world.open(&of_item(PLAIN));
        world.run(&mut state, Command::SetAreas(Areas::Both, Focus::Elsewhere));
        world.run(&mut state, Command::Open(location));
        state
    };
    let in_areas = |location, is_wide| {
        let mut state = world.open_as(Start {
            location,
            is_wide,
            ..Start::in_zone(Zone::UTC)
        });
        world.run(
            &mut state,
            Command::SetAreas(Areas::OneAtATime, Focus::Elsewhere),
        );
        state
    };
    // The list of what is at `path`, with the row that this one leads to open beside it.
    let in_list = |path: &str, opened: Option<ListRow>| {
        let mut state = world.open(path);
        world.run(&mut state, Command::SetAreas(Areas::List, Focus::Elsewhere));
        if let Some(row) = opened {
            world.run(&mut state, Command::Look(row));
        }
        state
    };
    let after = |path: &str, commands: Vec<Command>| {
        let mut state = world.open(path);
        for command in commands {
            world.run(&mut state, command);
        }
        state
    };
    let begin = |path: &str, task| after(path, vec![Command::Begin(task)]);
    let mut failed = State::new(Start::in_zone(Zone::UTC));
    failed.settle_with(|request| Some(request.failed(silence())));
    let mut noticed = world.open("/");
    let delete = |number| {
        Command::Change(Change::DeleteContext {
            context: context(number),
            descendants: 0,
        })
    };
    run(&mut noticed, [delete(TOUR)]);
    noticed.settle_with(|request| Some(request.failed(refusal(403, "no"))));
    run(&mut noticed, [Command::ToggleNotices]);
    let mut opened = drawer("/");
    run(&mut opened, [Command::ToggleContexts]);
    let mut filters = begin(&search, Task::FilterSearch);
    for edit in [
        FilterEdit::Add,
        FilterEdit::Op(2, Op::In),
        FilterEdit::Add,
        FilterEdit::Add,
        FilterEdit::Field(4, "created_at".into()),
    ] {
        run(&mut filters, [Command::EditFilter(edit)]);
    }
    let named = vec![
        Command::Begin(Task::CreateContext),
        Command::Write(Field::Name, "new".into()),
    ];
    let filled = after(&at(SHARE), named.clone());
    let mut sending = filled.clone();
    let create = sending.dialog().unwrap().command(sending.zone()).unwrap();
    run(&mut sending, [create]);
    let query = [named, vec![Command::ChooseKind(Kind::Query)]].concat();
    let mut chosen = begin(&at(PSYOPS), Task::MoveContext);
    world.run(&mut chosen, Command::ChooseParent(context(TOUR)));
    let mut states = vec![
        ("unread", State::new(Start::in_zone(Zone::UTC))),
        ("failed", failed),
        ("root", world.open("/")),
        ("context", world.open(&at(PSYOPS))),
        ("query context", world.open(&at(VIEWS))),
        ("second page", {
            let second = NonZeroU64::new(2).unwrap();
            after(&at(SHARE), vec![Command::ShowPage(second)])
        }),
        ("item", world.open(&of_item(PLAIN))),
        ("failed item", world.open(&of_item(FAILED))),
        ("analysis", world.open(&of_item(ANALYSIS))),
        ("search", world.open(&search)),
        ("empty search", world.open(&format!("{}/search", at(SHARE)))),
        ("signals", world.open("/signals")),
        ("nowhere", world.open("/nowhere")),
        ("narrow", drawer(&at(SHARE))),
        ("drawer", opened),
        ("notices", noticed),
        ("help", after("/", vec![Command::ShowHelp])),
        ("create", begin(&at(SHARE), Task::CreateContext)),
        ("create, filled in", filled),
        ("create, sending", sending),
        ("create, query", after(&at(SHARE), query)),
        ("rename", begin(&at(SHARE), Task::RenameContext)),
        ("move", begin(&at(PSYOPS), Task::MoveContext)),
        ("move, chosen", chosen),
        ("delete", begin(&at(SHARE), Task::DeleteContext)),
        ("delete, asked again", after("/", vec![delete(SHARE)])),
        ("delete item", begin(&of_item(PLAIN), Task::DeleteItem)),
        ("filters", filters),
        ("areas", in_areas(Location::HOME, true)),
        ("areas, chats", in_areas(Location::Chats, true)),
        (
            "areas, a chat",
            in_areas(Location::read(&chat_path(waiting())), true),
        ),
        (
            "areas, a new chat",
            in_areas(Location::Sessions(context(SHARE)), true),
        ),
        ("areas, narrow chats", in_areas(Location::Chats, false)),
        ("both areas", in_both(Location::Chats)),
        (
            "both areas, a chat",
            in_both(Location::read(&chat_path(waiting()))),
        ),
        (
            "both areas, a new chat",
            in_both(Location::Sessions(context(SHARE))),
        ),
        ("list", in_list(&at(PSYOPS), None)),
        (
            "list, an item",
            in_list(&at(PSYOPS), Some(ListRow::Item(item(ANALYSIS)))),
        ),
        (
            "list, a new chat",
            in_list(&format!("{}/chat", at(PSYOPS)), None),
        ),
        (
            "list of all chats, a chat",
            in_list("/chats", Some(ListRow::Chat(waiting()))),
        ),
        ("list, nowhere", {
            let mut state = in_list(&at(PSYOPS), None);
            run(&mut state, [Command::Look(ListRow::Item(item(ANALYSIS)))]);
            state.settle_with(|request| match request {
                Request::Item(_) => Some(request.failed(gone())),
                _ => world.answer(request),
            });
            state
        }),
    ];
    states.extend(chats(&world));
    states.extend(files(&world));
    states
}

/// A generator of its own, so that a failing walk can be walked again.
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let sides = u64::try_from(sides).unwrap();
        usize::try_from(self.0 % sides).unwrap()
    }
}
