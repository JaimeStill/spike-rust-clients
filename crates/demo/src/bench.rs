//! Measuring runs. They print the processor time of the whole process for each frame, from the start of
//! one to the start of the next, so that drawing, accessibility, and every thread are in it.

use crate::app::App;
use native_components::Theme;
use native_markdown::{self as markdown, Scroll};
use native_toolkit::router::Key;
use native_toolkit::{Backend, Input};
use rustix::time::{ClockId, clock_gettime};
use std::process::Command;
use std::time::{Duration, Instant};

/// Until everything is measured, and the harness has taken its first pictures.
const REST: Duration = Duration::from_secs(5);
/// The frames looked at from a change on, and one before: a window is resized before its frame.
const AROUND: usize = 90;
/// What a frame may take, in milliseconds.
const LIMIT: f64 = 4.0;
const ROUNDS: usize = 8;

/// What to measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// An answer arriving.
    Live,
    /// The conversation scrolling past, by steps and by pages.
    Scroll,
    /// Changes of width, text size, and theme, while an answer arrives.
    Changes,
    /// The focus going down the tree, a row each frame, then the root closing and opening.
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Width,
    Size,
    Theme,
}

enum Phase {
    /// Until this, and until the last frames were quick.
    Waiting(Instant),
    Running,
    Done,
}

pub struct Bench {
    measure: Measure,
    phase: Phase,
    before: Duration,
    frames: Vec<f64>,
    /// What the thread that draws took of each, which is what a person waits for.
    drawing: Vec<f64>,
    thread: Duration,
    started: Instant,
    /// The kernel's count of hundredths of a second when the run began.
    ticks: u64,
    /// What is changing, when it was asked for, and since which frame.
    change: Option<(Change, usize, Option<usize>)>,
    /// Each change made, and what its frames took.
    changes: Vec<(Change, Vec<f64>)>,
    width: f32,
    /// Whether it has gone over to whole pages.
    paging: bool,
    /// What draws the window.
    adapter: String,
}

impl Bench {
    pub fn new(measure: Measure, adapter: &str) -> Self {
        Self {
            adapter: adapter.to_owned(),
            measure,
            phase: Phase::Waiting(Instant::now()),
            before: used(),
            frames: Vec::new(),
            drawing: Vec::new(),
            thread: Duration::ZERO,
            started: Instant::now(),
            ticks: 0,
            change: None,
            changes: Vec::new(),
            width: 0.0,
            paging: false,
        }
    }

    /// Called as each frame starts.
    pub fn frame(&mut self, app: &mut App, input: &Input, backend: &mut dyn Backend) {
        let now = used();
        let took = (now - self.before).as_secs_f64() * 1000.0;
        self.before = now;
        let thread = time_on(ClockId::ThreadCPUTime);
        let drawn = (thread - self.thread).as_secs_f64() * 1000.0;
        self.thread = thread;
        let width = input.size.0;
        let resized = (width - self.width).abs() > 0.5;
        self.width = width;
        match self.phase {
            Phase::Waiting(since) => {
                if since.elapsed() >= REST {
                    println!("adapter {}", self.adapter);
                    println!("begin");
                    self.phase = Phase::Running;
                    self.started = Instant::now();
                    self.ticks = ticks();
                } else if self.measure == Measure::Changes {
                    app.stream_on();
                } else {
                    app.rest();
                }
                backend.wake();
            }
            Phase::Running => {
                self.frames.push(took);
                self.drawing.push(drawn);
                let more = match self.measure {
                    Measure::Live => app.stream.as_ref().is_some_and(|stream| !stream.done()),
                    Measure::Scroll => self.scroll(app, backend),
                    Measure::Changes => self.change(app, resized),
                    Measure::Tree => self.walk(app, backend),
                };
                if more {
                    backend.wake();
                } else {
                    self.finish();
                }
            }
            Phase::Done => {}
        }
    }

    /// Goes through the conversation from the start, a step each frame, then a page each frame.
    fn scroll(&mut self, app: &mut App, backend: &mut dyn Backend) -> bool {
        let elapsed = self.started.elapsed();
        let way = if self.frames.len() == 1 {
            Scroll::Start
        } else if elapsed < Duration::from_secs(5) {
            Scroll::Down
        } else {
            if !self.paging {
                println!("paging from frame {}", self.frames.len());
                self.paging = true;
            }
            Scroll::PageDown
        };
        app.transcript.run(markdown::Command::Scroll(way), backend);
        elapsed < Duration::from_millis(7500)
    }

    fn walk(&mut self, app: &mut App, backend: &mut dyn Backend) -> bool {
        let elapsed = self.started.elapsed();
        let frame = self.frames.len();
        if elapsed < Duration::from_secs(5) {
            app.press_in_tree(Key::Down, backend);
        } else {
            if !self.paging {
                println!("closing and opening from frame {frame}");
                app.press_in_tree(Key::Home, backend);
                self.paging = true;
            }
            match frame % 60 {
                0 => app.press_in_tree(Key::Left, backend),
                // Where it's still open, this would go on to the first row in it.
                30 if app.rows_in_tree() == 1 => app.press_in_tree(Key::Right, backend),
                _ => {}
            }
        }
        elapsed < Duration::from_secs(10)
    }

    /// Makes one change after another. Returns whether there are more to come.
    fn change(&mut self, app: &mut App, resized: bool) -> bool {
        app.stream_on();
        let frame = self.frames.len();
        match self.change {
            Some((change, _, Some(since))) => {
                if frame < since + AROUND {
                    return true;
                }
                let frames = self.frames[since.saturating_sub(1)..frame].to_vec();
                self.changes.push((change, frames));
                self.change = None;
            }
            Some((change, asked, None)) => {
                if resized {
                    self.change = Some((change, asked, Some(frame)));
                } else if frame > asked + 600 {
                    println!("the window wasn't resized");
                    self.change = None;
                    return false;
                }
                return true;
            }
            None => {}
        }
        let round = self.changes.len() / 3;
        if round == ROUNDS {
            return false;
        }
        let odd = round % 2 == 1;
        match self.changes.len() % 3 {
            0 => {
                let size = ["820x720", "390x720", "1000x720", "1280x720"][round % 4];
                // The command is started well before it acts, and its own time is its own.
                let act =
                    format!("sleep 0.7; swaymsg output HEADLESS-1 resolution {size} >/dev/null");
                let started = Command::new("sh").args(["-c", &act]).spawn();
                if let Err(fault) = started {
                    println!("can't resize the window: {fault}");
                    return false;
                }
                self.change = Some((Change::Width, frame, None));
            }
            1 => {
                app.theme.text = if odd { 15.0 } else { 18.0 };
                self.change = Some((Change::Size, frame, Some(frame)));
            }
            _ => {
                let text = app.theme.text;
                app.theme = Theme {
                    text,
                    ..Theme::new(!app.theme.dark)
                };
                self.change = Some((Change::Theme, frame, Some(frame)));
            }
        }
        true
    }

    fn finish(&mut self) {
        let seconds = self.started.elapsed().as_secs_f64();
        let rate = self.frames.len() as f64 / seconds;
        let summary = summary(&self.frames);
        println!("end {:?}: {summary}, {rate:.1} a second", self.measure);
        let over = self
            .frames
            .iter()
            .enumerate()
            .filter(|(_, took)| **took > LIMIT);
        let over: Vec<String> = over
            .map(|(at, took)| format!("{took:.1} at {at}"))
            .collect();
        let ticks = ticks() - self.ticks;
        println!(
            "the kernel's own count: {:.2} ms a frame",
            ticks as f64 * 10.0 / self.frames.len() as f64
        );
        println!("over {LIMIT} ms: {}: {}", over.len(), over.join(", "));
        println!("drawing thread: {}", self::summary(&self.drawing));
        for kind in [Change::Width, Change::Size, Change::Theme] {
            let of_kind = || self.changes.iter().filter(|(change, _)| *change == kind);
            if of_kind().next().is_none() {
                continue;
            }
            let all: Vec<f64> = of_kind().flat_map(|(_, frames)| frames.clone()).collect();
            let worst: Vec<String> = of_kind()
                .map(|(_, frames)| format!("{:.2}", frames.iter().copied().fold(0.0, f64::max)))
                .collect();
            println!(
                "{kind:?}: {}, worst of each {}",
                self::summary(&all),
                worst.join(" ")
            );
            let first: Vec<String> = of_kind()
                .map(|(_, frames)| {
                    let first = frames.iter().take(6).map(|took| format!("{took:.1}"));
                    first.collect::<Vec<_>>().join(" ")
                })
                .collect();
            println!("  first frames: {}", first.join(" | "));
        }
        println!("done");
        self.phase = Phase::Done;
    }
}

fn summary(frames: &[f64]) -> String {
    let mut sorted = frames.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let index = ((sorted.len() - 1) as f64 * share).round() as usize;
        sorted.get(index).copied().unwrap_or(0.0)
    };
    let mean = sorted.iter().sum::<f64>() / sorted.len().max(1) as f64;
    format!(
        "{} frames, median {:.2} ms, p95 {:.2}, worst {:.2}, mean {mean:.2}",
        sorted.len(),
        at(0.5),
        at(0.95),
        at(1.0)
    )
}

/// The processor time this process has used, on every thread.
fn used() -> Duration {
    time_on(ClockId::ProcessCPUTime)
}

fn time_on(clock: ClockId) -> Duration {
    let time = clock_gettime(clock);
    Duration::new(time.tv_sec.unsigned_abs(), time.tv_nsec as u32)
}

/// The same as `/proc` has it, in hundredths of a second.
fn ticks() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let fields = stat.rsplit(") ").next().unwrap_or_default().split(' ');
    let used = fields.skip(11).take(2);
    used.filter_map(|field| field.parse::<u64>().ok()).sum()
}
