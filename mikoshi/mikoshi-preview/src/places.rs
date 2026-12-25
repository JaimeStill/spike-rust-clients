//! Where everything stands, and how long a frame takes, for `mise run look:places` and `mise run look:frames`, which hold
//! this work to an earlier commit's. That may have no such file, so this one stands on what the crate has long had: what
//! `LOOK_SCREEN` and the other names of [`super::options`] open.

#![allow(clippy::unwrap_used, reason = "a measurement that can't be made ends")]

use crate::client::{Client, shipped};
use native_toolkit::contract::{Driver, Ink, Watched};
use std::fmt::Write as _;
use std::time::Instant;

/// The windows that a screen is looked at in: widths on both sides of the break, and heights down to a phone's on its side.
const WIDTHS: [f32; 5] = [320.0, 390.0, 768.0, 1280.0, 2560.0];
const HEIGHTS: [f32; 5] = [400.0, 500.0, 720.0, 844.0, 1200.0];
/// How many steps a window is given to come to rest, and how many are timed then.
const STEPS: (usize, usize) = (700, 2000);

type Shown = native_egui::testing::Contract<Client>;

fn client(width: f32) -> Client {
    let mut options = super::options().unwrap();
    options.is_wide = width >= 768.0;
    Client::new(options, shipped(), "none")
}

/// Which state the environment really opens. A name that this preview doesn't know is one of an earlier commit's own, or of
/// a later one's, and changes nothing: only this tells.
fn opened() -> String {
    let own = super::options().unwrap();
    format!("{:?}", (own.stock, own.talk, own.open, own.location))
}

/// Writes a line for which state it is, and one for each node that a tool is told of and each text that is drawn: the window, what it is, and where.
#[test]
#[ignore = "it writes what look:places compares"]
fn where_everything_stands() {
    let mut out = format!("opened\t{}\n", opened());
    for (width, height) in WIDTHS.iter().flat_map(|w| HEIGHTS.map(|h| (*w, h))) {
        let mut window = Shown::open((width, height), Watched::new(client(width)));
        // An answer on its way never comes to rest.
        for _ in 0..60 {
            window.frame();
        }
        let mut say = |what: String, [left, top, right, bottom]: [f64; 4]| {
            let what: String = what.replace(['\n', '\t'], " ").chars().take(120).collect();
            let place = format!("{left}\t{top}\t{right}\t{bottom}");
            writeln!(out, "{width}x{height}\t{what}\t{place}").unwrap();
        };
        window.told(|heard| {
            for (id, node) in &heard.nodes {
                let what = format!("{id:?} {:?} {:?}", node.role, node.label);
                if let Some(it) = node.bounds {
                    say(what, [it.left, it.top, it.right, it.bottom]);
                }
            }
        });
        for ink in window.screen() {
            if let Ink::Letters(own) = ink.what
                && let Some((_, at)) = own.all.first()
            {
                let words: String = own.all.iter().filter_map(|it| it.0).collect();
                say(
                    format!("text {} {words}", own.size),
                    [at.x, at.y, at.x, at.y].map(f64::from),
                );
            }
        }
    }
    std::fs::write(std::env::var("PLACES_TO").unwrap(), out).unwrap();
}

/// Prints how long a frame takes at rest, wide and narrow, in microseconds: the median, and what 19 of 20 stay under,
/// with which state it is.
#[test]
#[ignore = "it is a measurement, for look:frames"]
fn how_long_a_frame_takes() {
    for width in [1280.0, 390.0] {
        let mut window = native_egui::testing::open((width, 800.0), client(width));
        window.run_steps(STEPS.0);
        let mut times: Vec<_> = (0..STEPS.1)
            .map(|_| {
                let began = Instant::now();
                window.step();
                began.elapsed().as_micros()
            })
            .collect();
        times.sort_unstable();
        let at = |of: usize| times[times.len() * of / 20];
        println!("FRAME {width} {} {}\t{}", at(10), at(19), opened());
    }
}
