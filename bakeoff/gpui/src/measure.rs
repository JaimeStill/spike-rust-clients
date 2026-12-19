//! Measures frames and memory, when `LOOK_MEASURE` is `scroll` or `stream`, and prints the result.

use std::{env, fs, time::Duration};

use gpui_kit::{
    AnyWindowHandle, App, AsyncApp, Entity, Pixels, Result, Task, TaskExt as _, Window,
    profiler::FrameDurationSnapshot, px,
};

use crate::app::Bakeoff;

const SETTLE: Duration = Duration::from_secs(2);
const SCROLL_FRAMES: usize = 1000;
const SCROLL_STEP: Pixels = px(320.);

/// Runs the named measurement in a window once it opens, and leaves the window open.
pub fn start(window: Task<Result<(AnyWindowHandle, Entity<Bakeoff>)>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let (handle, view) = window.await?;
        match env::var("LOOK_MEASURE").as_deref() {
            Ok("scroll") => scroll(handle, view, cx).await,
            Ok("stream") => stream(handle, cx).await,
            _ => Ok(()),
        }
    })
    .detach_and_log_err(cx);
}

async fn scroll(handle: AnyWindowHandle, view: Entity<Bakeoff>, cx: &mut AsyncApp) -> Result<()> {
    cx.background_executor().timer(SETTLE).await;
    println!("resident at rest: {}", resident());
    let before = handle.update(cx, |_, window, _| window.frame_duration_snapshot())?;
    handle.update(cx, |_, _, cx| {
        let documents = view.read(cx).documents.clone();
        documents.update(cx, |documents, cx| documents.take_built(cx));
    })?;
    handle.update(cx, |_, window, _| step(view.clone(), SCROLL_FRAMES, window))?;
    loop {
        cx.background_executor().timer(SETTLE).await;
        let now = handle.update(cx, |_, window, _| window.frame_duration_snapshot())?;
        if now.draw_duration_histogram.len() - before.draw_duration_histogram.len()
            >= SCROLL_FRAMES as u64
        {
            report("scroll", now, &before);
            break;
        }
    }
    let built = handle.update(cx, |_, _, cx| {
        let documents = view.read(cx).documents.clone();
        documents.update(cx, |documents, cx| documents.take_built(cx))
    })?;
    println!("rows built per frame: {}", built / SCROLL_FRAMES);
    println!("resident after scrolling: {}", resident());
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

async fn stream(handle: AnyWindowHandle, cx: &mut AsyncApp) -> Result<()> {
    let before = handle.update(cx, |_, window, _| window.frame_duration_snapshot())?;
    cx.background_executor().timer(SETTLE * 3).await;
    let now = handle.update(cx, |_, window, _| window.frame_duration_snapshot())?;
    report("stream", now, &before);
    println!("resident after the stream: {}", resident());
    Ok(())
}

fn report(name: &str, now: FrameDurationSnapshot, before: &FrameDurationSnapshot) {
    for (kind, mut times, earlier) in [
        (
            "draw",
            now.draw_duration_histogram,
            &before.draw_duration_histogram,
        ),
        (
            "invalid to presented",
            now.dirty_to_present_histogram,
            &before.dirty_to_present_histogram,
        ),
        (
            "between presents",
            now.present_interval_histogram,
            &before.present_interval_histogram,
        ),
    ] {
        if times.subtract(earlier).is_err() {
            println!("{name}, {kind}: the earlier frames can't be taken away");
            continue;
        }
        let milliseconds = |nanoseconds: u64| nanoseconds as f64 / 1e6;
        println!(
            "{name}, {kind}: {} frames, median {:.2} ms, 95th {:.2} ms, 99th {:.2} ms, longest {:.2} ms",
            times.len(),
            milliseconds(times.value_at_quantile(0.5)),
            milliseconds(times.value_at_quantile(0.95)),
            milliseconds(times.value_at_quantile(0.99)),
            milliseconds(times.max()),
        );
    }
}

fn resident() -> String {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            let line = status.lines().find(|line| line.starts_with("VmRSS:"))?;
            Some(line.trim_start_matches("VmRSS:").trim().to_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned())
}
