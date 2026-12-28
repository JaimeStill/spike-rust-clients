//! The rule of what can't be taken back, frame by frame. The other rules let that time pass in as few frames as a person's window
//! shows, and so see neither the frames within it nor the very one it ends in.

use super::{Driver, FRAME_TIME, HEIGHT, Look, Mark, Open, STOOD, Seen, Watched};
use native_frame::App;
use native_interaction::Part;
use native_surface::Rect;
use std::fmt::Debug;

/// How long what can't be taken back stands before a press is for it, in seconds, counted here on its own.
const WAITS: f64 = 0.5;

/// So high that all of a page shows, however it is laid out.
const WHOLE: f32 = 3000.0;

/// How many frames a page has until it shows what it opens with.
const COMES: usize = 8;

/// A press is for what [can't be taken back](native_interface::Control::is_final) from the first frame on in which it has stood in
/// view for half a second, and in none before, by what the window tells whoever paints it. Meanwhile, once the window has come
/// to ask for no frame at once, nothing on the page moves, and no text comes or goes.
///
/// It is followed from the frame that the window opens with, since nothing else has moved it by then. Then a desktop makes the
/// window so high that all of the page shows. What that brings into view, or moves, takes no press until it has stood for that
/// long again, however long it was on the page. So every one is followed, but what is covered. Returns each, with whether
/// the first window showed less than half of it.
pub fn what_cant_be_taken_back_waits<D: Driver<A>, A: App<Id: Debug>>(
    open: &Open<'_, A>,
) -> Vec<(A::Id, bool)> {
    let app = Watched::new((open.app)(Look::default()));
    let mut window: D = D::open((open.width, HEIGHT), app);
    // Those of the last frame, each with where it is, and since when.
    let mut stand: Vec<(A::Id, Rect, f64)> = Vec::new();
    let mut still: Option<Vec<(String, Rect)>> = None;
    // Those that the first window showed, once it is made higher.
    let mut first: Option<Vec<A::Id>> = None;
    let mut waited = 0;
    for frame in 0..STOOD as usize * 8 {
        let now = window.app().now;
        let came = if frame == 0 {
            window.app().opened.unwrap_or(now)
        } else {
            now
        };
        let was = std::mem::take(&mut stand);
        for it in finals(&window) {
            let own =
                |(id, place, _): &&(A::Id, Rect, f64)| *id == it.id && is_near(place, &it.rect);
            let since = was.iter().find(own).map_or(came, |own| own.2);
            let has_stood = now - since >= WAITS;
            assert!(
                it.is_held != has_stood,
                "stands: {:?} takes a press: {}, after {:.3} s where it is",
                it.id,
                !it.is_held,
                now - since
            );
            stand.push((it.id, it.rect, since));
        }
        let last = stand.iter().map(|it| it.2).reduce(f64::max);
        waited += 1;
        let is_done = last.map_or(waited > COMES, |last| {
            now - last > WAITS + FRAME_TIME.as_secs_f64()
        });
        if is_done {
            let mut ids = stand.iter().map(|it| it.0.clone());
            if let Some(first) = &first {
                return ids.map(|id| (id.clone(), !first.contains(&id))).collect();
            }
            first = Some(ids.by_ref().collect());
            (still, waited) = (None, 0);
            window.resize((open.width, WHOLE));
            window.frame();
            continue;
        }
        let Some(last) = last else {
            window.frame();
            continue;
        };
        let placed = placed(&window);
        if let Some(still) = &still {
            let mut both = still.iter().zip(&placed);
            assert!(
                *still == placed,
                "stands: {:.3} s after what can't be taken back came, something moved: {:?}",
                now - last,
                both.find(|(before, now)| before != now)
            );
        } else if window.wakes().is_none_or(|time| time > FRAME_TIME) {
            still = Some(placed);
        }
        window.frame();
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
