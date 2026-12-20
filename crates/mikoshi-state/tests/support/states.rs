//! A state of every kind there is, and the dice that pick a walk through them.

use std::num::NonZeroU64;

use mikoshi_domain::filter::Op;
use mikoshi_state::command::{Change, Command, Field, FilterEdit, Kind, Task};
use mikoshi_state::location::Location;
use mikoshi_state::state::{Start, State};

use super::{
    ANALYSIS, FAILED, PLAIN, PSYOPS, SHARE, TOUR, VIEWS, World, context, item, refusal, silence,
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

/// A state of each kind, by name.
pub fn states() -> Vec<(&'static str, State)> {
    let world = World::new();
    let search = format!("{}/search?q=a&route[eq]=audio&kind[null]=", at(SHARE));
    let drawer = |path: &str| {
        world.open_as(Start {
            location: Location::read(path),
            is_wide: false,
            ..Start::default()
        })
    };
    let after = |path: &str, commands: Vec<Command>| {
        let mut state = world.open(path);
        for command in commands {
            world.run(&mut state, command);
        }
        state
    };
    let begin = |path: &str, task| after(path, vec![Command::Begin(task)]);
    let mut failed = State::default();
    failed.settle_with(|request| Some(request.clone().failed(silence())));
    let mut noticed = world.open("/");
    let delete = |number| {
        Command::Change(Change::DeleteContext {
            context: context(number),
            descendants: 0,
        })
    };
    run(&mut noticed, [delete(TOUR)]);
    noticed.settle_with(|request| Some(request.clone().failed(refusal(403, "no"))));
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
    vec![
        ("unread", State::default()),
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
    ]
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
