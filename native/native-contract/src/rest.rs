//! The rule of what an act leaves to be shown: nothing that no frame is asked for.

use super::covered::everything;
use super::{Driver, Open, go, start, stops};
use native_frame::App;
use native_interface::aria::{NodeId, ROOT};
use native_interface::{Key, Modifiers};
use native_surface::Point;
use native_surface::adapter::{Heard, HeardNode};
use std::fmt::Debug;

/// How many stops are tried.
const TRIED: usize = 24;
/// How many frames something may take until it rests: more than a second and a half of them.
const FRAMES: usize = 100;

/// Shows frames until the window rests. One that shows something under way never does, and nothing can be held to it.
fn rests<A: App>(window: &mut impl Driver<A>) -> bool {
    for _ in 0..FRAMES {
        if window.is_resting() {
            return true;
        }
        window.frame();
    }
    false
}

type Known = (Vec<(NodeId, HeardNode)>, Option<NodeId>);

/// What a tool finds as it goes through the window now, and where the focus is.
fn known(heard: &Heard) -> Known {
    let mut all: Vec<_> = everything(heard, ROOT).into_iter().collect();
    all.sort_unstable();
    let node = |id: &NodeId| Some((*id, heard.nodes.get(id)?.clone()));
    (all.iter().filter_map(node).collect(), heard.focus)
}

/// Whatever is done at a stop, by one key, one letter or one click, all that comes of it shows by itself: a frame more, which
/// nothing asked for, shows and tells no more. Only the stops that
/// `is_tried` says are. Returns how many were done.
pub fn all_of_it_comes<D: Driver<A>, A: App<Id: Debug>>(
    open: &Open<'_, A>,
    is_tried: impl Fn(&A::Id) -> bool,
) -> usize {
    type Act<'a, D> = (&'static str, &'a dyn Fn(&mut D, Point));
    let acts: [Act<'_, D>; 4] = [
        ("Enter", &|window, _| {
            window.key(Key::Enter, Modifiers::NONE, true)
        }),
        ("Space", &|window, _| {
            window.key(Key::Space, Modifiers::NONE, true)
        }),
        ("a letter", &|window, _| window.text("x")),
        ("a click", &|window, at| {
            window.button(at, false, true);
            window.button(at, false, false);
        }),
    ];
    let first = start::<D, A>(open);
    let mut done = 0;
    let all = stops(&first).into_iter().filter(|it| is_tried(it));
    for stop in all.take(TRIED) {
        for (what, act) in &acts {
            let mut window = start::<D, A>(open);
            go(&mut window, &stop);
            let Some(place) = window.app().whole(&stop) else {
                continue;
            };
            window.point(place.center());
            window.frame();
            if !rests(&mut window) {
                continue;
            }
            act(&mut window, place.center());
            window.frame();
            if !rests(&mut window) {
                continue;
            }
            let before = (window.screen(), window.told(known));
            for _ in 0..3 {
                window.frame();
            }
            assert!(
                window.screen() == before.0,
                "rest: after {what} on {stop:?}, it looked otherwise later"
            );
            assert!(
                window.told(known) == before.1,
                "rest: after {what} on {stop:?}, a tool was told more later"
            );
            done += 1;
        }
    }
    done
}
