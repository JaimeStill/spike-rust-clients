//! The rule of what something that opened and closed leaves behind: nothing. The window is then as one that is opened on the
//! same program, and does the same with what a person does next.

use super::covered::everything;
use super::{Driver, HEIGHT, LINES, Look, Open, Out, Watched, go, settle, start, stops};
use native_frame::App;
use native_interaction::Part;
use native_interface::aria::{Action, Bounds, NodeId, ROOT};
use native_interface::{Key, Kind, Modifiers};
use native_surface::Point;
use native_surface::adapter::{Heard, HeardNode};
use std::fmt::Debug;

/// How many stops are tried for what opens something, and how many of these are used.
const TRIED: usize = 24;
const OPENERS: usize = 3;
/// How many frames something may take until it rests: more than a second and a half of them.
const FRAMES: usize = 100;

/// What goes on beside it as something opens and closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beside {
    Nothing,
    /// The button is down on a text that follows a drag, and goes on moving.
    Drag,
    /// The same, and it stays where it is: what moves beneath what is open is for nothing there.
    Press,
    /// A tool has asked to have the last that there is in view.
    Ask,
}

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

/// How many layers are open, with the list of a select.
fn opened<A: App>(window: &impl Driver<A>) -> usize {
    let lists = window.app().drawn.iter();
    let lists = lists.filter(|it| it.part == Part::List).count();
    window.app().app.page().layers().len() + lists
}

/// The first of the page's controls that open something which Escape closes, and leave the page with the same stops.
fn openers<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> Vec<A::Id> {
    let window = start::<D, A>(open);
    let all = stops(&window);
    let page = window.used();
    let mut can = all.clone();
    can.retain(|id| {
        let control = page.find(id);
        control.is_some_and(|it| matches!(it.kind, Kind::Select { .. } | Kind::Button(_)))
    });
    let opens = |id: &A::Id| {
        let mut window = start::<D, A>(open);
        let before = opened(&window);
        go(&mut window, id);
        window.press(Key::Enter, Modifiers::NONE);
        settle(&mut window);
        let has_opened = opened(&window) > before;
        window.press(Key::Escape, Modifiers::NONE);
        settle(&mut window);
        has_opened && opened(&window) == before && stops(&window) == all
    };
    can.into_iter()
        .take(TRIED)
        .filter(opens)
        .take(OPENERS)
        .collect()
}

/// A text that follows a drag, where one begins there, and where it goes on to.
fn dragged<A: App>(window: &impl Driver<A>) -> Option<(A::Id, Point, Point)> {
    let page = window.used();
    let mut drawn = window.app().drawn.iter();
    let text = drawn.find(|it| {
        let is_seen = it.shown.width() > 80.0 && it.shown.height() > 10.0;
        let is_text = page.find(&it.id).is_none_or(|it| !it.kind.takes_text());
        it.drags && is_seen && is_text && !page.covers(&it.id)
    })?;
    let from = text.shown.corner().moved(4.0, 4.0);
    Some((text.id.clone(), from, text.shown.center()))
}

/// What a tool is told of that is the farthest out of the window.
fn farthest<A: App>(window: &impl Driver<A>) -> Option<NodeId> {
    window.told(|heard| {
        let rows = heard.nodes.iter().filter(|(_, node)| node.bounds.is_some());
        let far = |node: &HeardNode| {
            let out = |it: Bounds| (it.bottom - f64::from(HEIGHT)).max(-it.top);
            node.bounds.map_or(0.0, out)
        };
        rows.max_by(|one, two| far(one.1).total_cmp(&far(two.1)).then(one.0.cmp(two.0)))
            .map(|(id, _)| *id)
    })
}

/// Has something open and close with this beside it. Says whether that ends with it: a drag goes on under what lies beside its
/// text and covers nothing, for as long as the button is down.
fn walk<D: Driver<A>, A: App<Id: Debug>>(window: &mut D, by: &A::Id, beside: Beside) -> bool {
    let drag = dragged(window).filter(|_| matches!(beside, Beside::Drag | Beside::Press));
    if let Some((_, from, _)) = &drag {
        let from = *from;
        window.point(from);
        window.button(from, false, true);
        window.frame();
    }
    if beside == Beside::Ask
        && let Some(node) = farthest(window)
    {
        window.ask(Action::ScrollIntoView, node);
        window.frame();
    }
    go(window, by);
    window.press(Key::Enter, Modifiers::NONE);
    settle(window);
    let is_covered = |text: &A::Id| window.used().covers(text);
    let ends = drag.as_ref().is_none_or(|(text, ..)| is_covered(text));
    if let Some((_, _, to)) = drag.filter(|_| beside == Beside::Drag) {
        window.point(to);
        window.frame();
    }
    window.press(Key::Escape, Modifiers::NONE);
    settle(window);
    ends
}

/// What shows, and what a tool knows of it, or none where the window doesn't come to rest.
type Now = Option<(Vec<Out>, Known)>;
type Known = (Vec<(NodeId, HeardNode)>, Option<NodeId>);

/// What a tool finds as it goes through the window now, and where the focus is.
fn known(heard: &Heard) -> Known {
    let mut all: Vec<_> = everything(heard, ROOT).into_iter().collect();
    all.sort_unstable();
    let node = |id: &NodeId| Some((*id, heard.nodes.get(id)?.clone()));
    (all.iter().filter_map(node).collect(), heard.focus)
}

/// What it is like as a person goes on: with the focus there, the pointer over the page, and the wheel turned both ways.
fn goes_on<D: Driver<A>, A: App<Id: Debug>>(
    window: &mut D,
    by: &A::Id,
) -> Vec<(&'static str, Now)> {
    let to = dragged(window).map_or(Point::new(200.0, HEIGHT / 2.0), |(_, _, to)| to);
    let up = native_surface::Wheel {
        lines: -30.0 * LINES.lines,
        ..LINES
    };
    type Step<'a, D> = (&'static str, &'a dyn Fn(&mut D));
    let steps: [Step<'_, D>; 6] = [
        ("the focus came back", &|window| {
            window.point(Point::new(1.0, 1.0));
            go(window, by);
            window.tab(false);
            window.frame();
            go(window, by);
        }),
        ("the pointer moved", &|window| window.point(to)),
        ("and on", &|window| window.point(to.moved(9.0, 9.0))),
        ("the wheel turned", &|window| window.wheel(LINES)),
        ("and back", &|window| window.wheel(up)),
        ("the button went up", &|window| {
            window.button(to, false, false)
        }),
    ];
    let mut all = Vec::new();
    for (what, step) in steps {
        step(window);
        window.frame();
        if !rests(window) {
            all.push((what, None));
            break;
        }
        let screen = window.screen();
        all.push((what, Some((screen, window.told(known)))));
    }
    all
}

/// After something opened over the page and closed again, whatever went on beside it, the window goes on as one that was
/// opened on the same program then. Returns how many ways of that were compared.
pub fn nothing_is_left<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> usize {
    let mut compared = 0;
    for by in openers::<D, A>(open) {
        for beside in [Beside::Nothing, Beside::Drag, Beside::Ask] {
            let walked = |beside| {
                let mut window = start::<D, A>(open);
                let ends = walk(&mut window, &by, beside);
                (window, ends)
            };
            let (mut window, ends) = walked(beside);
            if !ends {
                continue;
            }
            let left = goes_on(&mut window, &by);
            // The program is that of a window which came the same way, since what goes on changes it. What a drag did under what
            // was open would be in the program by now, so that one's didn't move.
            let (mut other, _) = walked(match beside {
                Beside::Drag => Beside::Press,
                _ => beside,
            });
            let another = (open.app)(Look::default());
            let app = std::mem::replace(&mut other.app_mut().app, another);
            let mut fresh = D::open((open.width, HEIGHT), Watched::new(app));
            settle(&mut fresh);
            for ((what, left), (_, fresh)) in left.iter().zip(&goes_on(&mut fresh, &by)) {
                let case = format!("by {by:?} with {beside:?}, as {what}");
                let (left, fresh) = match (left, fresh) {
                    (Some(left), Some(fresh)) => (left, fresh),
                    (None, None) => break,
                    _ => panic!("left: {case}, only one of it and a fresh window comes to rest"),
                };
                let mut both = left.0.iter().zip(&fresh.0);
                let other = both.find(|(one, two)| one != two);
                let is_same = left.0 == fresh.0;
                assert!(
                    is_same,
                    "left: {case}, it looks otherwise than a fresh one: {other:?}"
                );
                let mut both = left.1.0.iter().zip(&fresh.1.0);
                let other = both.find(|(one, two)| one != two);
                let is_same = left.1 == fresh.1;
                assert!(
                    is_same,
                    "left: {case}, a tool knows otherwise than of a fresh one: {other:?}"
                );
            }
            compared += usize::from(left.first().is_some_and(|(_, now)| now.is_some()));
        }
    }
    compared
}

/// Whatever is done at a stop, by one key, one letter or one click, all that comes of it shows by itself: a frame more, which
/// nothing asked for, shows and tells no more. Returns how many were done.
pub fn all_of_it_comes<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> usize {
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
    for stop in stops(&first).into_iter().take(TRIED) {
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
