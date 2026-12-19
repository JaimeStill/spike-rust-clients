//! A measuring run: it scrolls the list or lets the answer stream, then prints what it recorded.

use std::time::{Duration, Instant};

use eframe::egui::Context;

use super::list::ROW_HEIGHT;
use crate::model::documents::COUNT;
use crate::model::stats::{Frames, memory};

const REST: Duration = Duration::from_secs(2);
const WARM: Duration = Duration::from_secs(1);
const SCROLL_SECONDS: f32 = 10.0;

/// What to measure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// The list scrolling from its start to its end.
    Scroll,
    /// The answer arriving.
    Live,
    /// Memory at rest, with nothing moving.
    Rest,
}

enum Phase {
    Waiting(Instant),
    Warming(Instant),
    Moving(Instant),
    Settling(Instant),
    Done,
}

pub struct Bench {
    measure: Measure,
    phase: Phase,
    frames: Frames,
    offset: Option<f32>,
}

impl Bench {
    pub fn new(measure: Measure) -> Self {
        Self {
            measure,
            phase: Phase::Waiting(Instant::now()),
            frames: Frames::default(),
            offset: None,
        }
    }

    /// Where the list should be scrolled to, while this moves it.
    pub fn list_offset(&self) -> Option<f32> {
        self.offset
    }

    /// Records the last frame and moves the run along.
    pub fn frame(&mut self, ctx: &Context, frame: &eframe::Frame, live: bool) {
        match self.phase {
            Phase::Waiting(since) => {
                if self.measure == Measure::Live && live {
                    self.phase = Phase::Warming(Instant::now());
                } else if since.elapsed() >= REST {
                    println!("{}", adapter(frame));
                    println!("at rest: {}", memory());
                    self.phase = match self.measure {
                        Measure::Scroll => begin(),
                        Measure::Rest | Measure::Live => Phase::Done,
                    };
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(REST);
                }
            }
            Phase::Warming(since) => {
                if since.elapsed() >= WARM {
                    self.phase = begin();
                }
            }
            Phase::Moving(since) => {
                if let Some(seconds) = frame.info().cpu_usage {
                    self.frames.record(seconds);
                }
                let share = since.elapsed().as_secs_f32() / SCROLL_SECONDS;
                let moving = if self.measure == Measure::Scroll {
                    self.offset = Some(share.min(1.0) * COUNT as f32 * ROW_HEIGHT);
                    share < 1.0
                } else {
                    live
                };
                if moving {
                    ctx.request_repaint();
                } else {
                    println!("end {:?}: {}", self.measure, self.frames.summary());
                    println!("{}", adapter(frame));
                    self.phase = Phase::Settling(Instant::now());
                    ctx.request_repaint_after(REST);
                }
            }
            Phase::Settling(since) => {
                self.offset = None;
                if since.elapsed() >= REST {
                    println!("after {:?}: {}", self.measure, memory());
                    self.phase = Phase::Done;
                } else {
                    ctx.request_repaint_after(REST);
                }
            }
            Phase::Done => {}
        }
    }
}

/// Starts the span, and says so to a process that measures from outside.
fn begin() -> Phase {
    println!("begin");
    Phase::Moving(Instant::now())
}

fn adapter(frame: &eframe::Frame) -> String {
    frame.wgpu_render_state().map_or_else(
        || "no adapter".to_owned(),
        |state| {
            let info = state.adapter.get_info();
            format!(
                "adapter {} ({:?}, {:?}), driver {} {}",
                info.name, info.backend, info.device_type, info.driver, info.driver_info
            )
        },
    )
}
