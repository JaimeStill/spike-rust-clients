//! The rules for a screen: that a click and a key are two ways to the same, and that something that covers others
//! keeps everything a person does from them.

use super::{
    Driver, Heard, LINES, Mark, Open, Seen, controls, focus, is_shown_by, settle, stand, start,
    wait,
};
use native_frame::App;
use native_interaction::Part;
use native_interface::aria::{Action, Node, NodeId, ROOT, Role};
use native_interface::{Key, Kind, Modifiers, Stop, node_id};
use native_surface::{Point, Wheel};
use native_view::divide;
use std::collections::HashSet;
use std::fmt::Debug;

/// How many places a rule tries, over the whole window.
const ACROSS: u8 = 5;
const DOWN: u8 = 8;

fn seen<A: App>(window: &impl Driver<A>, at: Point) -> Option<Seen<A::Id>> {
    let mut drawn = window.app().drawn.iter().rev();
    drawn.find(|it| it.shown.contains(at)).cloned()
}

/// Of every control in view that a click does something on, the click sends the very command that its key sends,
/// once. The next option of a choice is an arrow away. Returns how many were compared.
pub fn a_click_is_its_key<D, A>(open: &Open<'_, A>) -> usize
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let window = start::<D, A>(open);
    let app = window.app();
    let page = window.used();
    let mut pairs: Vec<(Point, Seen<A::Id>, Key)> = Vec::new();
    for it in &app.drawn {
        let at = it.shown.center();
        let is_here = |hit: Seen<A::Id>| hit.id == it.id && hit.part == it.part;
        let Some(control) = page
            .find(&it.id)
            .filter(|_| seen(&window, at).is_some_and(is_here))
        else {
            continue;
        };
        let key = match (it.part, &control.kind) {
            (Part::Key(key), _) => key,
            (Part::Whole, Kind::Check { .. }) => Key::Space,
            (Part::Whole, role) if role.click().is_some() => Key::Enter,
            (Part::Option(index), Kind::Choice { chosen, .. }) => match chosen {
                Some(chosen) if index == chosen + 1 => Key::Right,
                Some(chosen) if index + 1 == *chosen => Key::Left,
                _ => continue,
            },
            _ => continue,
        };
        // Tab stops at each, so a person gets there with the keyboard alone.
        let is_row = matches!(control.kind, Kind::Row { .. });
        assert!(
            control.stop == Stop::Tab || is_row || page.covers(&it.id),
            "keys: no Tab stops at {:?}",
            it.id
        );
        if !page.covers(&it.id) {
            pairs.push((at, it.clone(), key));
        }
    }
    drop(page);
    for (at, it, key) in &pairs {
        let mut clicked = start::<D, A>(open);
        // What stands beside it may have come in the frame before.
        let turns = clicked.used().takes_turns(&it.id);
        if turns {
            wait(&mut clicked);
        }
        clicked.click(*at);
        settle(&mut clicked);
        let mut pressed = start::<D, A>(open);
        pressed.app_mut().goes = Some(it.id.clone());
        pressed.frame();
        assert!(
            focus(&pressed, "it was sent there") == it.id,
            "keys: {:?} can't have the focus",
            it.id
        );
        if turns {
            wait(&mut pressed);
        }
        // The way there may have scrolled it, and what can't be taken back takes no press until it has stood.
        stand(&mut pressed);
        pressed.press(*key, Modifiers::NONE);
        settle(&mut pressed);
        let (click, press) = (&clicked.app().sent, &pressed.app().sent);
        assert!(
            click == press,
            "keys: on {:?}, a click sends {click:?}, and {key:?} sends {press:?}",
            it.id
        );
        let most = page_refuses(&clicked, &it.id);
        assert!(
            click.len() == 1 || most,
            "keys: a click on {:?} sent {click:?}",
            it.id
        );
    }
    pairs.len()
}

/// Whether a control that sent nothing had a reason for it.
fn page_refuses<A: App>(window: &impl Driver<A>, id: &A::Id) -> bool {
    let control = window.used().find(id);
    window.app().sent.is_empty() && control.is_some_and(|control| control.refused.is_some())
}

/// Nothing that a person does reaches what is covered, or goes through something that does nothing, such as a
/// dialog's ground: not a click, a tap, a drag, the wheel, or the pointer that only passes. Nothing covered is drawn
/// over what covers it. An accessibility tool is shown what isn't covered and not what is, has the focus in a dialog that
/// says it's modal, and can't do anything with what is covered.
pub fn nothing_reaches_what_is_covered<D, A>(open: &Open<'_, A>)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: Debug>,
{
    let mut window = start::<D, A>(open);
    let app = window.app();
    let page = window.used();
    let is_covered = |it: &Seen<A::Id>| page.covers(&it.id);
    for (place, it) in app.drawn.iter().enumerate() {
        let over = app.drawn[place + 1..].iter().find(|over| {
            let shared = over.shown.cut(&it.shown);
            is_covered(over) && shared.width() > 0.0 && shared.height() > 0.0
        });
        if let Some(over) = over.filter(|_| !is_covered(it)) {
            panic!("cover: {:?} is covered, and lies over {:?}", over.id, it.id);
        }
    }
    let shown = window.told(shown);
    for (id, _) in controls(&page) {
        let is_shown = shown.contains(&node_id(&id));
        if page.covers(&id) {
            // As HTML's `inert` beneath a modal dialog: a tool reads the dialog alone.
            assert!(!is_shown, "cover: a tool is shown {id:?}, which is covered");
            continue;
        }
        // A row that isn't in view may be told of later.
        let is_drawn = app.drawn.iter().any(|it| it.id == id);
        assert!(is_shown || !is_drawn, "cover: a tool isn't shown {id:?}");
    }
    let covered: Vec<A::Id> = controls(&page)
        .into_iter()
        .filter_map(|(id, _)| page.covers(&id).then_some(id))
        .collect();
    let is_modal = covered.is_empty() || window.told(is_in_modal);
    assert!(
        is_modal,
        "cover: a tool isn't told that the focus is in a modal dialog"
    );
    let mut places: Vec<Point> = Vec::new();
    let beneath = app
        .drawn
        .iter()
        .filter(|it| is_covered(it) && it.shown.width() > 1.0);
    places.extend(beneath.take(40).map(|it| it.shown.center()));
    for part in 0..ACROSS * DOWN {
        let (column, row) = (f32::from(part % ACROSS), f32::from(part / ACROSS));
        let (wide, high) = (
            open.width / f32::from(ACROSS),
            super::HEIGHT / f32::from(DOWN),
        );
        places.push(Point::new((column + 0.5) * wide, (row + 0.5) * high));
    }
    drop(page);
    let actions = [
        Action::Click,
        Action::Focus,
        Action::Expand,
        Action::Collapse,
        Action::ScrollIntoView,
    ];
    for id in covered.iter().take(40) {
        let before = (focus(&window, "it opened"), window.app().ran);
        for action in actions {
            window.ask(action, node_id(id));
            settle(&mut window);
        }
        let after = (focus(&window, "a tool asked"), window.app().ran);
        assert!(
            before == after,
            "cover: a tool can do something with {id:?}, which is covered"
        );
    }
    // What is in a list may be no control, such as a text. Hidden, it is still in the tree, and a tool can still ask.
    let beneath: Vec<NodeId> = window.told(|heard| {
        let nodes = heard.nodes.iter();
        let mut modal = nodes.filter(|(_, node)| node.role == Role::Dialog && node.modal);
        let over = modal.next().map(|(id, _)| within(heard, *id));
        let all = everything(heard, ROOT).into_iter();
        over.map_or(Vec::new(), |over| {
            all.filter(|id| *id != ROOT && !over.contains(id)).collect()
        })
    });
    window.rest();
    let before = window.screen();
    // One at a time and in a fixed order, so that no node's scroll is undone by a later one's.
    let mut beneath = beneath;
    beneath.sort_unstable();
    for node in beneath {
        window.ask(Action::ScrollIntoView, node);
        window.frame();
        assert!(
            window.screen() == before,
            "cover: a tool can scroll what is covered, to {node:?}"
        );
    }
    for at in places {
        through::<D, A>(&mut window, at);
    }
}

fn through<D, A>(window: &mut D, at: Point)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: Debug>,
{
    let hit = seen(window, at);
    let (does_nothing, is_covered) = match &hit {
        None => (true, false),
        Some(hit) => {
            let page = window.used();
            if !page.covers(&hit.id)
                && is_shown_by(&page, &hit.id, &window.app().scrolled)
                && divide(hit.shown).1.contains(at)
            {
                // The scroll bar of a list that has more than it shows is there, which a person drags, and which says so
                // under the pointer. So nothing is held at such a place: a click, a tap, a drag, the wheel or the pointer on
                // that strip may send something, move the focus, or change the pointer or what shows.
                return;
            }
            let control = page.find(&hit.id);
            let is_ground =
                control.is_some_and(|it| it.stop != Stop::Tab && matches!(it.kind, Kind::Inert));
            (is_ground, page.covers(&hit.id))
        }
    };
    if !does_nothing && !is_covered {
        return;
    }
    let name = hit
        .as_ref()
        .map_or("nothing".to_owned(), |hit| format!("{:?}", hit.id));
    window.point(Point::new(-9.0, -9.0));
    window.frame();
    window.rest();
    let before = (
        focus(window, "it opened"),
        window.app().ran,
        window.screen(),
    );
    let marks = window.app().marks().len();
    let check = |window: &mut D, what: &str| {
        window.frame();
        window.rest();
        assert!(
            window.shape().is_none(),
            "cover: {what} {name} at {at:?} changes the pointer"
        );
        assert!(
            window.app().ran == before.1,
            "cover: {what} {name} at {at:?} sends {:?}",
            window.app().sent.last()
        );
        assert!(
            focus(window, what) == before.0,
            "cover: {what} {name} at {at:?} moves the focus"
        );
        let now = window.screen();
        let mut both = now.iter().zip(&before.2);
        let other = both.find(|(now, before)| now != before);
        // What shows less than is said of it, such as a line that is cut, has all of that as its hint, which shows over
        // the rest and changes none of it.
        let is_hint = !is_covered && other.is_none() && is_its_hint(window, hit.as_ref(), marks);
        assert!(
            now == before.2 || now.len() > before.2.len() && is_hint,
            "cover: {what} {name} at {at:?} changes what shows, at first {other:?}"
        );
    };
    window.point(at);
    check(window, "passing over");
    window.click(at);
    check(window, "a click on");
    window.button(at, false, true);
    window.frame();
    let to = at.moved(30.0, -40.0);
    window.point(to);
    window.frame();
    window.button(to, false, false);
    window.point(at);
    check(window, "a drag from");
    if is_covered {
        window.finger(at, true);
        window.frame();
        window.point(to);
        window.frame();
        window.finger(to, false);
        check(window, "a finger drawn from");
        window.point(at);
        window.wheel(LINES);
        check(window, "the wheel over");
        window.wheel(Wheel {
            lines: 0.0,
            points: -50.0,
        });
        check(window, "two fingers over");
    }
}

/// Whether all that was painted after so many marks is the hint of what lies there, which the frame says that it showed: its
/// ground, and all that is said of the thing, where that wasn't to be read whole.
fn is_its_hint<A: App>(window: &impl Driver<A>, hit: Option<&Seen<A::Id>>, before: usize) -> bool {
    let Some(hit) = hit.filter(|hit| window.memory().hinted() == Some(&hit.id)) else {
        return false;
    };
    let page = window.used();
    let Some(control) = page.find(&hit.id) else {
        return false;
    };
    let all = control.said();
    let says_all = |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == all);
    let Some((before, hint)) = window.app().marks().split_at_checked(before) else {
        return false;
    };
    let is_there =
        |mark: &&Mark| matches!(mark, Mark::Text(it) if hit.rect.contains(it.rect.corner()));
    let was_whole = before.iter().filter(is_there).any(says_all);
    !was_whole && matches!(hint, [Mark::Fill(..), words] if says_all(words))
}

/// Whether the focus is in a dialog that keeps a tool in it.
fn is_in_modal(heard: &Heard) -> bool {
    let Some(focus) = heard.focus else {
        return false;
    };
    heard.nodes.iter().any(|(id, node)| {
        let is_modal = node.role == Role::Dialog && node.modal;
        is_modal && within(heard, *id).contains(&focus)
    })
}

/// Every node that a tool shows a person.
fn shown(heard: &Heard) -> HashSet<NodeId> {
    within(heard, ROOT)
}

/// What a tool is shown beneath `top`: hidden nodes are left out, with all beneath them.
fn within(heard: &Heard, top: NodeId) -> HashSet<NodeId> {
    gather(heard, top, |node| !node.hidden)
}

/// Everything beneath `top`, hidden or not.
pub fn everything(heard: &Heard, top: NodeId) -> HashSet<NodeId> {
    gather(heard, top, |_| true)
}

fn gather(heard: &Heard, top: NodeId, is_in: impl Fn(&Node) -> bool) -> HashSet<NodeId> {
    let mut found = HashSet::new();
    let mut left = vec![top];
    while let Some(id) = left.pop() {
        if let Some(node) = heard.nodes.get(&id).filter(|node| is_in(node)) {
            found.insert(id);
            left.extend(node.children.iter().copied());
        }
    }
    found
}

/// A drag whose release is never heard ends all the same: the pointer that moves on drags nothing, and the release
/// that comes late is no click.
pub fn a_lost_release_ends_it<D, A>(open: &Open<'_, A>)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: Debug>,
{
    let window = start::<D, A>(open);
    let mut places: Vec<(A::Id, Point, bool)> = Vec::new();
    for it in &window.app().drawn {
        let is_new = places.iter().all(|(id, ..)| *id != it.id);
        let is_seen = it.shown.width() > 1.0 && it.shown.height() > 1.0;
        let hit = seen(&window, it.shown.center());
        let is_on_top = hit.is_some_and(|hit| hit.id == it.id);
        if is_seen
            && is_on_top
            && is_new
            && places.len() < 12
            && (it.drags || it.part == Part::Whole)
        {
            places.push((it.id.clone(), it.shown.center(), it.drags));
        }
    }
    for (id, at, is_drag) in places {
        // One that is let go tells the program where, which one that ends unheard doesn't. So it is held to itself: it stays
        // where it is as the pointer moves on.
        let is_slider =
            (window.used().find(&id)).is_some_and(|it| matches!(it.kind, Kind::Slider(_)));
        let [lost, heard] = [true, false].map(|is_lost| {
            let mut window = start::<D, A>(open);
            window.point(at);
            window.button(at, false, true);
            window.frame();
            let on = at.moved(-30.0, 10.0);
            window.point(on);
            window.frame();
            if is_lost || is_slider {
                window.lose();
            } else {
                window.button(on, false, false);
            }
            window.frame();
            if is_lost && is_slider {
                window.point(at.moved(80.0, 30.0));
                window.frame();
            } else {
                window.point(at.moved(40.0, 30.0));
                window.frame();
            }
            if is_drag {
                window.rest();
            } else {
                // It was a click, which may have started what goes on, such as a message on its way.
                settle(&mut window);
            }
            window
        });
        // What is no drag is a click where the button went up.
        let (lost, heard) = (lost.screen(), heard.screen());
        let mut both = lost.iter().zip(&heard);
        let other = both.find(|(lost, heard)| lost != heard);
        assert!(
            !is_drag || lost == heard,
            "lost: a drag on {id:?} goes on after the window went away, at first {other:?}"
        );
        let mut window = start::<D, A>(open);
        window.point(at);
        window.button(at, false, true);
        window.frame();
        window.lose();
        window.frame();
        // A slider may tell of the press itself, as it goes there.
        let before = if is_slider {
            window.app().sent.len()
        } else {
            0
        };
        window.button(at, false, false);
        settle(&mut window);
        let sent = &window.app().sent[before..];
        assert!(
            sent.is_empty(),
            "lost: {id:?} sent {sent:?} for a release that came late"
        );
    }
}
