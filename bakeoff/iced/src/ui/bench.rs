//! Timing a busy span, for README.md: frames, processor time, and with the `measure` feature Iced's
//! own profile of each frame.
use std::time::Instant;

/// What keeps the window busy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// The list scrolls from end to end.
    Scroll,
    /// The answer streams.
    Live,
}

impl Job {
    /// Reads `BENCH`.
    pub fn from_env() -> Option<Self> {
        match std::env::var("BENCH").as_deref() {
            Ok("scroll") => Some(Self::Scroll),
            Ok("live") => Some(Self::Live),
            _ => None,
        }
    }
}

/// The start of a busy span.
#[derive(Debug, Clone, Copy)]
pub struct Start {
    at: Instant,
    frames: u64,
    processor: Option<u64>,
}

impl Start {
    /// Starts the span.
    pub fn new(frames: u64) -> Self {
        print_memory();
        #[cfg(feature = "measure")]
        profile::take();
        Self {
            at: Instant::now(),
            frames,
            processor: processor_ticks(),
        }
    }

    /// Ends the span, and prints what it took.
    #[expect(
        clippy::print_stdout,
        reason = "the numbers are for the person measuring"
    )]
    pub fn finish(self, frames: u64) {
        let seconds = self.at.elapsed().as_secs_f64();
        let frames = frames - self.frames;
        println!(
            "bench: {frames} frames in {seconds:.2} s, {:.1}/s",
            frames as f64 / seconds
        );
        if let (Some(start), Some(end)) = (self.processor, processor_ticks()) {
            // Linux counts in ticks of 10 ms.
            let per_frame = (end - start) as f64 * 10.0 / frames.max(1) as f64;
            println!("bench: processor {per_frame:.2} ms per frame, all threads");
        }
        print_memory();
        #[cfg(feature = "measure")]
        profile::print();
    }
}

/// Prints the resident memory, and how much of it is anonymous, where `/proc` tells.
#[expect(
    clippy::print_stdout,
    reason = "the numbers are for the person measuring"
)]
fn print_memory() {
    let Ok(memory) = std::fs::read_to_string("/proc/self/smaps_rollup") else {
        return;
    };
    let of = |name: &str| {
        let line = memory.lines().find(|line| line.starts_with(name));
        let kilobytes = line.and_then(|line| line.split_whitespace().nth(1)?.parse().ok());
        kilobytes.unwrap_or(0_u64) / 1024
    };
    println!(
        "bench: memory {} MB resident, {} MB anonymous",
        of("Rss:"),
        of("Anonymous:")
    );
}

/// The user and system time of all threads so far, where `/proc` tells.
fn processor_ticks() -> Option<u64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let mut fields = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    Some(fields.next()?.parse::<u64>().ok()? + fields.next()?.parse::<u64>().ok()?)
}

#[cfg(feature = "measure")]
pub mod profile {
    //! Iced's own spans, which it sends to a server: here, a thread of the same program.
    use iced::futures::StreamExt;
    use iced_beacon::{Event, Span};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    /// Work in each frame: all but waiting for the screen, and all of it.
    static FRAMES: Mutex<Vec<(Duration, Duration)>> = Mutex::new(Vec::new());

    /// Starts collecting.
    pub fn start() {
        std::thread::spawn(|| {
            let Ok(runtime) = tokio::runtime::Runtime::new() else {
                return;
            };
            runtime.block_on(async {
                let mut events = Box::pin(iced_beacon::run());
                let mut work = Duration::ZERO;
                while let Some(event) = events.next().await {
                    let Event::SpanFinished { duration, span, .. } = event else {
                        continue;
                    };
                    match span {
                        Span::View { .. }
                        | Span::Layout { .. }
                        | Span::Interact { .. }
                        | Span::Draw { .. } => work += duration,
                        Span::Present {
                            prepare, render, ..
                        } => {
                            let sum = |s: iced_beacon::span::present::Stage| {
                                s.quads + s.triangles + s.shaders + s.text + s.images
                            };
                            let drawn = work + sum(prepare) + sum(render);
                            FRAMES
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .push((drawn, work + duration));
                            work = Duration::ZERO;
                        }
                        _ => {}
                    }
                }
            });
        });
    }

    /// Empties the collection.
    pub fn take() -> Vec<(Duration, Duration)> {
        std::mem::take(&mut *FRAMES.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Prints the median and the 95th percentile.
    #[expect(
        clippy::print_stdout,
        reason = "the numbers are for the person measuring"
    )]
    pub fn print() {
        std::thread::sleep(Duration::from_millis(200));
        let frames = take();
        let show = |name: &str, mut times: Vec<Duration>| {
            times.sort();
            let at = |percent: usize| {
                let time = times.get(times.len().saturating_sub(1) * percent / 100);
                time.map_or(0.0, |time| time.as_secs_f64() * 1000.0)
            };
            println!(
                "bench: {name} median {:.2} ms, 95th {:.2} ms, {} frames",
                at(50),
                at(95),
                times.len()
            );
        };
        show("work", frames.iter().map(|frame| frame.0).collect());
        show("with present", frames.iter().map(|frame| frame.1).collect());
    }
}
