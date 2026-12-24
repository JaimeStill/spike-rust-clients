//! A text on one line that ends early.

use native_toolkit::{Job, Laid};
use std::rc::Rc;

/// Lays a text out on one line this wide, and ends it early with an ellipsis where it has no room. `lay` is a backend's, or
/// what stands in for one.
pub fn cut(lay: &mut dyn FnMut(Job) -> Rc<Laid>, job: &Job, width: f32) -> Rc<Laid> {
    const DOTS: &str = "\u{2026}";
    let one_line = |mut job: Job| {
        job.width = f32::INFINITY;
        job
    };
    let whole = lay(one_line(job.clone()));
    if whole.width <= width {
        return whole;
    }
    let lines = whole.lines();
    let stops = lines.first().map_or(&[][..], |line| &line.stops);
    // The ellipsis looks as the letter before it does.
    let ends = |end: usize| {
        let end = job.text[..end].trim_end().len();
        let mut ended = one_line(Job {
            text: String::new(),
            styles: Vec::new(),
            ..job.clone()
        });
        for (range, style) in &job.styles {
            if range.start == 0 || range.start < end {
                ended.push(
                    &job.text[range.start..range.end.min(end).max(range.start)],
                    style.clone(),
                );
            }
        }
        if let Some((range, _)) = ended.styles.last_mut() {
            ended.text.push_str(DOTS);
            range.end = ended.text.len();
        }
        ended
    };
    let dots = lay(ends(0)).width;
    let fits = stops.iter().rfind(|(_, x)| x + dots + 1.0 <= width);
    lay(ends(fits.map_or(0, |(offset, _)| *offset)))
}
