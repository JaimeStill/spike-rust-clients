//! What a measuring run records: frame times, frame rate, and resident memory.

use std::time::Instant;

/// Frames drawn since the first was recorded.
#[derive(Debug, Default)]
pub struct Frames {
    started: Option<Instant>,
    milliseconds: Vec<f32>,
}

impl Frames {
    /// Records a frame by the seconds of work it took.
    pub fn record(&mut self, seconds: f32) {
        self.started.get_or_insert_with(Instant::now);
        self.milliseconds.push(seconds * 1000.0);
    }

    /// Says how the recorded frames went.
    pub fn summary(&mut self) -> String {
        let count = self.milliseconds.len();
        let elapsed = self.started.map_or(0.0, |at| at.elapsed().as_secs_f64());
        self.milliseconds.sort_by(f32::total_cmp);
        let at = |share: f64| {
            let index = (count as f64 * share) as usize;
            self.milliseconds.get(index).copied().unwrap_or_default()
        };
        format!(
            "frames {count}, {:.1} per second, work median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            count as f64 / elapsed,
            at(0.5),
            at(0.95),
            self.milliseconds.last().copied().unwrap_or_default(),
        )
    }
}

/// Resident and peak memory as the system reports them, where it has `/proc`.
pub fn memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let lines: Vec<_> = status
        .lines()
        .filter(|line| {
            ["VmRSS", "VmHWM", "RssAnon", "RssFile"]
                .iter()
                .any(|name| line.starts_with(name))
        })
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    if lines.is_empty() {
        "memory unknown on this system".to_owned()
    } else {
        lines.join(", ")
    }
}
