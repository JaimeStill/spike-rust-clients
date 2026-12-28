//! The rule of what can't be taken back, frame by frame. The other rules let that time pass in as few frames as a person's window
//! shows, and so see neither the frames within it nor the very one it ends in.

use super::{Driver, FRAME_TIME, HEIGHT, Look, Mark, Open, STOOD, Seen, Watched};
use native_frame::App;
use native_interaction::Part;
use native_surface::Rect;
use std::fmt::Debug;

/// How long what can't be taken back stands before a press is for it, in seconds, counted here on its own.
const WAITS: f64 = 0.5;

/// A press is for what [can't be taken back](native_interface::Control::is_final) from the first frame on in which it has stood in
/// view for half a second, and in none before, by what the window tells whoever paints it. In that time nothing on the page
/// moves, and no text comes or goes. Returns how many it followed: what is covered, or shows by less than half, is none of them.
///
/// It is followed from the frame that the window opens with, since nothing else has moved it by then.
pub fn what_cant_be_taken_back_waits<D: Driver<A>, A: App<Id: Debug>>(
    open: &Open<'_, A>,
) -> usize {
    let app = Watched::new((open.app)(Look::default()));
    let mut window: D = D::open((open.width, HEIGHT), app);
    // Each with where it is, and since when.
    let mut stand: Vec<(A::Id, Rect, f64)> = Vec::new();
    let mut before = placed(&window);
    for _ in 0..STOOD * 4 {
        let (now, opened) = (window.app().now, window.app().opened);
        let since = if stand.is_empty() { opened } else { None };
        let finals = finals(&window);
        if finals.is_empty() {
            return 0;
        }
        let was = std::mem::take(&mut stand);
        for it in &finals {
            let own = was.iter().find(|(id, place, _)| *id == it.id && is_near(place, &it.rect));
            let since = own.map_or(since.unwrap_or(now), |own| own.2);
            let has_stood = now - since >= WAITS;
            assert!(
                it.is_held != has_stood,
                "stands: {:?} takes a press: {}, after {:.3} s where it is",
                it.id,
                !it.is_held,
                now - since
            );
            stand.push((it.id.clone(), it.rect, since));
        }
        let last = stand.iter().map(|it| it.2).fold(0.0, f64::max);
        if now - last >= WAITS + 2.0 * FRAME_TIME.as_secs_f64() {
            return stand.len();
        }
        window.frame();
        let after = placed(&window);
        if now > last {
            let mut both = before.iter().zip(&after);
            let moved = both.find(|(before, after)| before != after);
            assert!(
                before == after,
                "stands: {:.3} s after {:?} came, something moved: {moved:?}",
                now - last,
                finals.first().map(|it| &it.id)
            );
        }
        before = after;
    }
    panic!("stands: what can't be taken back never stands still");
}

/// What of it is in view, by at least half of its height, with nothing over it.
fn finals<A: App>(window: &impl Driver<A>) -> Vec<Seen<A::Id>> {
    let page = window.used();
    let is_one = |it: &&Seen<A::Id>| {
        it.part == Part::Whole
            && page.find(&it.id).is_some_and(|it| it.is_final)
            && !page.covers(&it.id)
            && it.shown.height() >= it.rect.height() / 2.0
    };
    let drawn = window.app().drawn.iter().filter(is_one);
    drawn.cloned().collect()
}

/// Where every control and every text is.
fn placed<A: App<Id: Debug>>(window: &impl Driver<A>) -> Vec<(String, Rect)> {
    let app = window.app();
    let texts = app.marks.iter().filter_map(|mark| match mark {
        Mark::Text(it) => Some((it.text.clone(), it.rect)),
        _ => None,
    });
    let controls = app.drawn.iter().map(|it| (format!("{:?}", it.id), it.rect));
    controls.chain(texts).collect()
}

fn is_near(one: &Rect, other: &Rect) -> bool {
    (one.left - other.left).abs() <= 1.0 && (one.top - other.top).abs() <= 1.0
}
