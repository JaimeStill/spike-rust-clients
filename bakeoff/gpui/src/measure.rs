//! Measures frames when `LOOK_MEASURE` is `scroll` or `stream`, and prints the result.

use std::{
    env,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyWindowHandle, App, AsyncApp, Entity, Pixels, Result, Task, TaskExt as _, Window,
    profiler::{self, FrameEvent, FrameTimingCollector},
    px,
};

use crate::app::Bakeoff;

const SETTLE: Duration = Duration::from_secs(2);
const SCROLL_FRAMES: usize = 1001;
const SCROLL_STEP: Pixels = px(320.);
const STREAM: Duration = Duration::from_secs(20);

/// Runs the named measurement in a window once it opens, and leaves the window open.
pub fn start(window: Task<Result<(AnyWindowHandle, Entity<Bakeoff>)>>, cx: &mut App) {
    profiler::set_trace_enabled(true);
    let frames = FrameTimingCollector::new();
    cx.spawn(async move |cx| {
        let (handle, view) = window.await?;
        match env::var("LOOK_MEASURE").as_deref() {
            Ok("scroll") => scroll(handle, view, cx).await,
            Ok("stream") => stream(handle, frames, cx).await,
            _ => Ok(()),
        }
    })
    .detach_and_log_err(cx);
}

async fn scroll(handle: AnyWindowHandle, view: Entity<Bakeoff>, cx: &mut AsyncApp) -> Result<()> {
    cx.background_executor().timer(SETTLE).await;
    let mut frames = FrameTimingCollector::new();
    let take_built = |cx: &mut AsyncApp| {
        handle.update(cx, |_, _, cx| {
            let documents = view.read(cx).documents.clone();
            documents.update(cx, |documents, cx| documents.take_built(cx))
        })
    };
    take_built(cx)?;
    handle.update(cx, |_, window, _| step(view.clone(), SCROLL_FRAMES, window))?;
    let mut work = Work::default();
    while work.frames.len() < SCROLL_FRAMES {
        cx.background_executor().timer(SETTLE).await;
        work.add(frames.collect_unseen());
    }
    work.report("scroll", handle, cx)?;
    println!("rows built per frame: {}", take_built(cx)? / SCROLL_FRAMES);
    Ok(())
}

fn step(view: Entity<Bakeoff>, left: usize, window: &mut Window) {
    if left == 0 {
        return;
    }
    window.on_next_frame(move |window, cx| {
        let documents = view.read(cx).documents.clone();
        documents.update(cx, |documents, cx| documents.scroll_by(SCROLL_STEP, cx));
        step(view, left - 1, window);
    });
}

async fn stream(
    handle: AnyWindowHandle,
    mut frames: FrameTimingCollector,
    cx: &mut AsyncApp,
) -> Result<()> {
    cx.background_executor().timer(STREAM).await;
    let mut work = Work::default();
    work.add(frames.collect_unseen());
    work.report("stream", handle, cx)
}

struct Frame {
    draw: Duration,
    submit: Duration,
    total: Duration,
    presented: Instant,
}

#[derive(Default)]
struct Work {
    drawn: Option<(Instant, Instant)>,
    frames: Vec<Frame>,
}

impl Work {
    fn add(&mut self, events: Vec<FrameEvent>) {
        for event in events {
            match event {
                FrameEvent::Draw(frame) => self.drawn = Some((frame.draw_start, frame.draw_end)),
                FrameEvent::Present(present) => {
                    if let Some((start, end)) = self.drawn.take() {
                        self.frames.push(Frame {
                            draw: end.duration_since(start),
                            submit: present.present_duration(),
                            total: present.present_end.duration_since(start),
                            presented: present.present_end,
                        });
                    }
                }
            }
        }
    }

    fn report(&self, name: &str, handle: AnyWindowHandle, cx: &mut AsyncApp) -> Result<()> {
        let gpu = handle.update(cx, |_, window, _| window.gpu_specs())?;
        println!("{name}, adapter: {gpu:?}");
        for (part, time) in [
            ("build", (|frame| frame.draw) as fn(&Frame) -> Duration),
            ("submit", |frame| frame.submit),
            ("frame work", |frame| frame.total),
        ] {
            let mut times: Vec<_> = self.frames.iter().map(time).collect();
            times.sort_unstable();
            let at = |percent: usize| {
                let index = (times.len() * percent / 100).min(times.len().saturating_sub(1));
                times.get(index).map_or(0., Duration::as_secs_f64) * 1000.
            };
            println!(
                "{name}, {part}: median {:.2} ms, 95th {:.2} ms, longest {:.2} ms",
                at(50),
                at(95),
                at(100),
            );
        }
        if let [first, .., last] = self.frames.as_slice() {
            let seconds = last.presented.duration_since(first.presented);
            println!(
                "{name}, presented: {} frames, {:.1} a second",
                self.frames.len(),
                (self.frames.len() - 1) as f64 / seconds.as_secs_f64(),
            );
        }
        Ok(())
    }
}
