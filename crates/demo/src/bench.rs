//! Measuring runs. They print the processor time of the whole process for each frame, from the start of
//! one to the start of the next, so that drawing, accessibility, and every thread are in it. Beside it
//! they print the time of the thread that draws alone.

use crate::app::App;
use crate::client::Client;
use native_components::Theme;
use native_markdown::{self as markdown, Scroll};
use native_toolkit::router::Key;
use native_toolkit::{Backend, Input};
use std::process::Command;
use std::time::{Duration, Instant};

/// Until everything is measured, and the harness has taken its first pictures.
const REST: Duration = Duration::from_secs(5);
/// The frames looked at from a change on, and one before: a window is resized before its frame.
const AROUND: usize = 90;
/// What a frame may take, and what none may with an accessibility tool, in milliseconds.
const LIMITS: [f64; 2] = [4.0, 8.0];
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
    /// A dialog opening and closing over the whole screen.
    Dialog,
    /// The drawer doing so, where the window is narrow.
    Drawer,
    /// An accessibility tool that starts to listen. None may when the run begins.
    Connect,
}

/// An app that can be measured.
pub trait Subject {
    /// Called each frame until the run begins.
    fn wait(&mut self, measure: Measure);
    /// Called in each frame of a run, to do what is measured. Returns whether there is more to come, which is
    /// never so for what the app hasn't.
    fn step(&mut self, bench: &mut Bench, is_resized: bool, backend: &mut dyn Backend) -> bool;
    /// How many rows its tree has.
    fn rows(&self) -> usize;
    /// Does what a key means on the tree's row with the focus.
    fn press(&mut self, key: Key, backend: &mut dyn Backend);
}

impl Subject for App {
    fn wait(&mut self, measure: Measure) {
        if measure == Measure::Changes {
            self.stream_on();
        } else {
            self.rest();
        }
    }

    fn step(&mut self, bench: &mut Bench, is_resized: bool, backend: &mut dyn Backend) -> bool {
        match bench.measure {
            Measure::Live => self.stream.as_ref().is_some_and(|stream| !stream.done()),
            Measure::Scroll => bench.scroll(|way| {
                self.transcript.run(markdown::Command::Scroll(way), backend);
            }),
            Measure::Changes => bench.change(self, is_resized),
            Measure::Tree => bench.walk(self, backend),
            Measure::Dialog | Measure::Drawer | Measure::Connect => bench.lacks(),
        }
    }

    fn rows(&self) -> usize {
        self.rows_in_tree()
    }

    fn press(&mut self, key: Key, backend: &mut dyn Backend) {
        self.press_in_tree(key, backend);
    }
}

impl Subject for Client {
    fn wait(&mut self, _measure: Measure) {}

    fn step(&mut self, bench: &mut Bench, _is_resized: bool, backend: &mut dyn Backend) -> bool {
        match bench.measure {
            Measure::Live => self.answer_on(),
            Measure::Tree => bench.walk(self, backend),
            Measure::Dialog => bench.open_and_close(|is_open| self.open_dialog(is_open)),
            Measure::Drawer => bench.open_and_close(|is_open| self.open_drawer(is_open)),
            Measure::Scroll => bench.scroll(|way| self.scroll(way, backend)),
            Measure::Changes | Measure::Connect => bench.lacks(),
        }
    }

    fn rows(&self) -> usize {
        self.rows_in_tree()
    }

    fn press(&mut self, key: Key, backend: &mut dyn Backend) {
        self.press_in_tree(key, backend);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Width,
    Size,
    Theme,
    Open,
    Close,
    Connect,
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
    pub fn frame(&mut self, app: &mut impl Subject, input: &Input, backend: &mut dyn Backend) {
        let now = used();
        let took = (now - self.before).as_secs_f64() * 1000.0;
        self.before = now;
        let thread = time_on(Clock::Thread);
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
                } else {
                    app.wait(self.measure);
                }
                backend.wake();
            }
            Phase::Running => {
                self.frames.push(took);
                self.drawing.push(drawn);
                let is_more = if self.measure == Measure::Connect {
                    self.connect(input.listener.is_some())
                } else {
                    app.step(self, resized, backend)
                };
                if is_more {
                    backend.wake();
                } else {
                    self.finish();
                }
            }
            Phase::Done => {}
        }
    }

    fn lacks(&self) -> bool {
        println!("this screen has nothing for {:?}", self.measure);
        false
    }

    /// Opens something and closes it again, as often as `ROUNDS` says.
    fn open_and_close(&mut self, act: impl FnOnce(bool) -> bool) -> bool {
        let frame = self.frames.len();
        if let Some((change, asked, _)) = self.change {
            if frame < asked + AROUND {
                return true;
            }
            self.changes
                .push((change, self.frames[asked - 1..frame].to_vec()));
            self.change = None;
        }
        if self.changes.len() == 2 * ROUNDS {
            return false;
        }
        let opens = self.changes.len().is_multiple_of(2);
        let change = if opens { Change::Open } else { Change::Close };
        self.change = Some((change, frame, Some(frame)));
        act(opens) || self.lacks()
    }

    /// Has a tool listen after a while, and waits until it has been told.
    fn connect(&mut self, is_heard: bool) -> bool {
        let frame = self.frames.len();
        match self.change {
            None if is_heard => {
                println!("a tool was listening already");
                false
            }
            None if frame == AROUND => {
                let call = "gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
                            --method org.freedesktop.DBus.Properties.Set \
                            org.a11y.Status IsEnabled '<true>' >/dev/null";
                let started = Command::new("sh").args(["-c", call]).spawn();
                if let Err(fault) = &started {
                    println!("no tool can listen: {fault}");
                }
                self.change = Some((Change::Connect, frame, None));
                started.is_ok()
            }
            None => true,
            Some((change, asked, None)) => {
                if is_heard {
                    self.change = Some((change, asked, Some(frame)));
                } else if frame > asked + 600 {
                    println!("no tool came");
                    return false;
                }
                true
            }
            Some((change, _, Some(since))) => {
                if frame < since + AROUND {
                    return true;
                }
                let frames = self.frames[since..frame].to_vec();
                self.changes.push((change, frames));
                let worst = self.drawing[since..frame].iter().copied();
                let worst = worst.fold(0.0, f64::max);
                println!("the thread that draws took {worst:.2} ms at most once it listened");
                false
            }
        }
    }

    /// Goes through the conversation from the start, a step each frame, then a page each frame.
    fn scroll(&mut self, mut go: impl FnMut(Scroll)) -> bool {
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
        go(way);
        elapsed < Duration::from_millis(7500)
    }

    fn walk(&mut self, app: &mut impl Subject, backend: &mut dyn Backend) -> bool {
        let elapsed = self.started.elapsed();
        let frame = self.frames.len();
        if elapsed < Duration::from_secs(5) {
            app.press(Key::Down, backend);
        } else {
            if !self.paging {
                println!("closing and opening from frame {frame}");
                app.press(Key::Home, backend);
                self.paging = true;
            }
            match frame % 60 {
                0 => app.press(Key::Left, backend),
                // Where it's still open, this would go on to the first row in it.
                30 if app.rows() == 1 => app.press(Key::Right, backend),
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
        let ticks = ticks() - self.ticks;
        println!(
            "the kernel's own count: {:.2} ms a frame",
            ticks as f64 * 10.0 / self.frames.len() as f64
        );
        report_over(&self.frames);
        println!("drawing thread: {}", self::summary(&self.drawing));
        report_over(&self.drawing);
        for kind in [
            Change::Width,
            Change::Size,
            Change::Theme,
            Change::Open,
            Change::Close,
            Change::Connect,
        ] {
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

/// Prints the frames that took more than each limit.
fn report_over(frames: &[f64]) {
    for limit in LIMITS {
        let over = frames.iter().enumerate().filter(|(_, took)| **took > limit);
        let over: Vec<String> = over
            .map(|(at, took)| format!("{took:.1} at {at}"))
            .collect();
        println!("  over {limit} ms: {}: {}", over.len(), over.join(", "));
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
        "{} frames, median {:.2} ms, p95 {:.2}, p99 {:.2}, worst {:.2}, mean {mean:.2}",
        sorted.len(),
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    )
}

/// The processor time this process has used, on every thread.
fn used() -> Duration {
    time_on(Clock::Process)
}

/// Whose time is counted.
#[derive(Clone, Copy)]
enum Clock {
    Process,
    Thread,
}

/// Whether this system has the clocks that a run needs.
pub const CAN_MEASURE: bool = cfg!(unix);

#[cfg(unix)]
fn time_on(clock: Clock) -> Duration {
    use rustix::time::{ClockId, clock_gettime};
    let time = clock_gettime(match clock {
        Clock::Process => ClockId::ProcessCPUTime,
        Clock::Thread => ClockId::ThreadCPUTime,
    });
    Duration::new(time.tv_sec.unsigned_abs(), time.tv_nsec as u32)
}

/// Nothing, where [`CAN_MEASURE`] says so.
#[cfg(not(unix))]
fn time_on(clock: Clock) -> Duration {
    match clock {
        Clock::Process | Clock::Thread => Duration::ZERO,
    }
}

/// The same as `/proc` has it, in hundredths of a second.
fn ticks() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let fields = stat.rsplit(") ").next().unwrap_or_default().split(' ');
    let used = fields.skip(11).take(2);
    used.filter_map(|field| field.parse::<u64>().ok()).sum()
}
