//! Prints what a live answer costs, for `measure.py`.

use std::time::{Duration, Instant};

const STARTUP: Duration = Duration::from_secs(1);
const REST: Duration = Duration::from_secs(2);

/// The frames of a live answer. The first second is left out, and memory is read two seconds after
/// the end.
pub struct Measure {
    opened: Instant,
    began: Option<Instant>,
    ended: Option<Instant>,
    rested: bool,
    work: Vec<Duration>,
}

impl Measure {
    pub fn new(now: Instant) -> Self {
        Self {
            opened: now,
            began: None,
            ended: None,
            rested: false,
            work: Vec::new(),
        }
    }

    /// Counts a frame that took this much work.
    pub fn frame(&mut self, now: Instant, work: Duration, live: bool) {
        if let Some(ended) = self.ended {
            if !self.rested && now - ended >= REST {
                self.rested = true;
                println!("at rest: {}", resident());
            }
            return;
        }
        let Some(began) = self.began else {
            if now - self.opened >= STARTUP {
                println!("begin");
                self.began = Some(now);
            }
            return;
        };
        self.work.push(work);
        if !live {
            self.ended = Some(now);
            self.work.sort_unstable();
            let at =
                |part: usize| self.work[(self.work.len() - 1) * part / 100].as_secs_f64() * 1e3;
            println!(
                "end live frames {}, {:.1} per second, work median {:.2} ms, p95 {:.2}",
                self.work.len(),
                self.work.len() as f64 / (now - began).as_secs_f64(),
                at(50),
                at(95),
            );
        }
    }

    /// Whether it needs more frames to finish.
    pub fn waits(&self) -> bool {
        !self.rested
    }
}

/// The memory this process holds, where the system tells.
fn resident() -> String {
    std::fs::read_to_string("/proc/self/smaps_rollup")
        .ok()
        .and_then(|text| {
            let line = text.lines().find(|line| line.starts_with("Rss:"))?;
            Some(line.split_whitespace().collect::<Vec<_>>().join(" "))
        })
        .unwrap_or_else(|| "unknown".to_owned())
}
