//! Times what a frame asks of a tree of 5,000 rows:
//!
//! ```sh
//! cargo run --release -p mikoshi-state --example rows
//! ```

use std::hint::black_box;
use std::time::{Duration, Instant};

use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::Zone;
use mikoshi_state::command::{Command, Task};
use mikoshi_state::focus::Focus;
use mikoshi_state::request::{Answer, Request};
use mikoshi_state::state::Start;
use mikoshi_state::state::State;
use mikoshi_state::tree::{RowKey, TreeId};
use native_core::page::Page;

const ROWS: u32 = 5_000;
const VISIBLE: usize = 40;
const TIMES: u32 = 200;

fn child(number: u32) -> Result<Context, Box<dyn std::error::Error>> {
    Ok(Context::new(ContextParts {
        id: format!("00000000-0000-0000-0000-{number:012}").parse()?,
        parent: Some(ContextId::ROOT),
        name: Name::new(format!("context {number:05}"))?,
        contents: Contents::Explicit,
        created: "2026-12-19T16:03:28Z".parse()?,
    })?)
}

fn time(what: &str, mut work: impl FnMut()) {
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..TIMES {
        let start = Instant::now();
        work();
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let median = times[times.len() / 2];
    let worst = times[times.len() - 1];
    println!("{what}: {median:?} (median), {worst:?} (worst)");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let children: Vec<Context> = (1..ROWS).map(child).collect::<Result<_, _>>()?;
    let mut state = State::new(Start::in_zone(Zone::UTC));
    state.settle_with(|request| match request {
        Request::Children(..) => Some(Answer::Children(Ok(Page {
            size: children.len(),
            items: children.iter().cloned().map(Ok).collect(),
            more: false,
            next: None,
            page: None,
            total: None,
        }))),
        _ => None,
    });
    let side = TreeId::Side;
    let count = state.tree(side).map_or(0, |tree| tree.count());
    println!("{count} rows");
    let middle = count / 2;
    let visible = middle..middle + VISIBLE;
    time("40 rows in sight", || {
        black_box(state.row_controls(side, visible.clone()));
    });
    let rows: Vec<RowKey> = state.tree(side).map_or(Vec::new(), |tree| {
        visible
            .clone()
            .filter_map(|it| tree.row(it))
            .map(|row| row.key)
            .collect()
    });
    time("40 rows in sight, one by one", || {
        for key in &rows {
            black_box(state.control(&Focus::row(side, *key)));
        }
    });
    time("every control", || {
        black_box(state.controls());
    });
    let mut open = false;
    time("closing or opening the root, with the layout", || {
        let toggle = if open {
            Command::Expand(side, ContextId::ROOT)
        } else {
            Command::Collapse(side, ContextId::ROOT)
        };
        open = !open;
        _ = black_box(state.run(toggle));
    });
    _ = state.run(Command::Begin(Task::CreateContext));
    time("40 rows in sight, under a dialog", || {
        black_box(state.row_controls(side, visible.clone()));
    });
    Ok(())
}
