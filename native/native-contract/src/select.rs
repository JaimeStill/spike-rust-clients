//! The rules for each select and each menu of a page, with its list open: that it takes what a person does, and nothing under it does,
//! and that it lies in the window.

use super::{
    Driver, HEIGHT, Look, Open, Seen, WIDTHS, Watched, fits, focus, settle, start_at, stops,
};
use native_frame::App;
use native_interaction::Part;
use native_interface::aria::Action;
use native_interface::{Control, Key, Modifiers, node_id};
use native_surface::Point;
use std::fmt::Debug;

/// How many options of a select a rule chooses, from the first, and how many of its page's selects are looked at.
const OPTIONS: usize = 4;
const SELECTS: usize = 8;
/// The heights that a list has to fit in, beside the usual one: a phone's with its keyboard up, and one lower still.
const LOW: [f32; 2] = [500.0, 300.0];
/// The width of a phone, which has the low heights too, as a wide window has.
const NARROW: f32 = WIDTHS[1];

/// The page's selects and menus that can be used, by Tab's order.
fn selects<A: App>(window: &impl Driver<A>) -> Vec<(A::Id, Control<A::Command>)> {
    let page = window.used();
    let all = stops(window).into_iter();
    let all = all.filter_map(|id| page.find(&id).map(|control| (id, control)));
    let usable = |(_, it): &(A::Id, Control<A::Command>)| {
        let has_options = it
            .kind
            .opens()
            .is_some_and(|(options, _)| !options.is_empty());
        has_options && it.refused.is_none()
    };
    all.filter(usable).take(SELECTS).collect()
}

/// The options of a select that are drawn, each with its place among them.
type Options<I> = Vec<(usize, Seen<I>)>;

/// What of a select is drawn: its options, and the list around them.
fn drawn<A: App>(app: &Watched<A>, id: &A::Id) -> (Options<A::Id>, Option<Seen<A::Id>>) {
    let own = app.drawn.iter().filter(|it| it.id == *id);
    let options = own.clone().filter_map(|it| match it.part {
        Part::Option(index) => Some((index, it.clone())),
        _ => None,
    });
    let list = own.clone().find(|it| it.part == Part::List).cloned();
    (options.collect(), list)
}

/// Every way to open a list opens it and sends nothing, Escape closes it and does nothing else, and an option is chosen
/// alike by keys and by a double click: by its own command, once, or by none where it was chosen. A click on the list, wherever
/// that lies over, is never one on what is under it. Returns how many options were chosen by a click and by keys.
pub fn a_list_takes_what_is_done_on_it<D, A>(open: &Open<'_, A>) -> usize
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let mut alike = 0;
    for (id, control) in selects(&super::start::<D, A>(open)) {
        let start = || start_at::<D, A>(open, &id);
        opens(&start, &id);
        let Some((options, _)) = control.kind.opens() else {
            continue;
        };
        for index in 0..options.len().min(OPTIONS) {
            let mut window = start();
            window.press(Key::Enter, Modifiers::NONE);
            window.press(Key::Home, Modifiers::NONE);
            for _ in 0..index {
                window.press(Key::Down, Modifiers::NONE);
            }
            settle(&mut window);
            let (options, _) = drawn(window.app(), &id);
            let place = options.iter().find(|(own, _)| *own == index);
            let place = place.unwrap_or_else(|| panic!("select: {id:?}'s {index} isn't in view"));
            let at = place.1.shown.center();
            window.press(Key::Enter, Modifiers::NONE);
            settle(&mut window);
            let mut clicked = start();
            clicked.press(Key::Enter, Modifiers::NONE);
            clicked.press(Key::Home, Modifiers::NONE);
            for _ in 0..index {
                clicked.press(Key::Down, Modifiers::NONE);
            }
            settle(&mut clicked);
            clicked.click(at);
            // The second of a double click is for nothing, whatever stands under the option.
            clicked.click(at);
            settle(&mut clicked);
            let due: Vec<_> = control.kind.pick(index).into_iter().cloned().collect();
            for (what, sent) in [
                ("keys", &window.app().sent),
                ("a double click", &clicked.app().sent),
            ] {
                assert!(
                    *sent == due,
                    "select: {what} on {id:?}'s option {index} sent {sent:?}, not {due:?}"
                );
            }
            alike += 1;
        }
        nothing_under_it(&start, &id, &control);
    }
    alike
}

fn opens<D, A>(start: &impl Fn() -> D, id: &A::Id)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: Debug>,
{
    type Way<'a, D> = (&'a str, &'a dyn Fn(&mut D));
    let field = |window: &D| {
        let mut own = window.app().drawn.iter();
        let own = own.find(|it| it.id == *id && it.part == Part::Whole);
        own.map(|it| it.shown.center())
    };
    let key = |key| move |window: &mut D| window.press(key, Modifiers::NONE);
    let ask = |action| move |window: &mut D| window.ask(action, node_id(id));
    let ways: [Way<'_, D>; 7] = [
        ("Enter", &key(Key::Enter)),
        ("Space", &key(Key::Space)),
        ("Up", &key(Key::Up)),
        ("Down", &key(Key::Down)),
        ("a click", &|window: &mut D| {
            let at = field(window).unwrap_or_else(|| panic!("select: {id:?} isn't in view"));
            window.click(at);
        }),
        ("a tool's click", &ask(Action::Click)),
        ("a tool", &ask(Action::Expand)),
    ];
    for (what, way) in ways {
        let mut window = start();
        way(&mut window);
        settle(&mut window);
        let (options, list) = drawn(window.app(), id);
        assert!(
            list.is_some() && !options.is_empty(),
            "select: {what} doesn't open {id:?}"
        );
        let sent = &window.app().sent;
        assert!(sent.is_empty(), "select: {what} on {id:?} sent {sent:?}");
        assert!(
            focus(&window, what) == *id,
            "select: {what} moves the focus"
        );
        let is_expanded = |window: &D| window.told(|heard| heard.nodes[&node_id(id)].expanded);
        assert_eq!(is_expanded(&window), Some(true), "select: {id:?} by {what}");
        window.press(Key::Escape, Modifiers::NONE);
        settle(&mut window);
        assert!(
            drawn(window.app(), id).1.is_none(),
            "select: Escape leaves {id:?} open"
        );
        let sent = &window.app().sent;
        assert!(sent.is_empty(), "select: Escape on {id:?} sent {sent:?}");
        assert!(
            focus(&window, "Escape") == *id,
            "select: Escape moves the focus"
        );
        assert_eq!(is_expanded(&window), Some(false), "select: {id:?} closed");
    }
}

/// Clicks all over the open list send an option's command or nothing.
fn nothing_under_it<D, A>(start: &impl Fn() -> D, id: &A::Id, control: &Control<A::Command>)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let opened = || {
        let mut window = start();
        window.press(Key::Enter, Modifiers::NONE);
        settle(&mut window);
        window
    };
    let (_, list) = drawn(opened().app(), id);
    let Some(list) = list else {
        return;
    };
    for part in 0..12_u8 {
        let (across, down) = (f32::from(part % 3), f32::from(part / 3));
        let at = Point::new(
            list.shown.left + list.shown.width() * (across + 0.5) / 3.0,
            list.shown.top + list.shown.height() * (down + 0.5) / 4.0,
        );
        let mut window = opened();
        let (options, _) = drawn(window.app(), id);
        let on = options.iter().find(|(_, it)| it.shown.contains(at));
        let due = on.and_then(|(index, _)| control.kind.pick(*index));
        let due: Vec<_> = due.into_iter().cloned().collect();
        window.click(at);
        settle(&mut window);
        let sent = &window.app().sent;
        assert!(
            *sent == due,
            "select: a click at {at:?} on {id:?}'s list sent {sent:?}, not {due:?}"
        );
    }
}

/// At every width, and in low windows both narrow and wide, the list lies in the window and beside its select, with the
/// active option in view and painted as everything has to be. Fails where a select could be opened nowhere, since nothing
/// was looked at then. Returns how many lists were opened.
pub fn a_list_fits<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>, worn: Look) -> usize {
    let mut all = 0;
    let mut window = D::open((WIDTHS[4], HEIGHT), Watched::new((open.app)(worn)));
    settle(&mut window);
    for (id, _) in selects(&window) {
        let mut opened = 0;
        let wider = WIDTHS.into_iter().filter(|it| *it != NARROW);
        for width in [NARROW].into_iter().chain(wider) {
            // Dark has the same places, so there it is looked at once, for its colors.
            if worn.dark && opened > 0 {
                break;
            }
            let is_low_too = !worn.dark && (width == NARROW || width == WIDTHS[4]);
            let low = LOW.into_iter().filter(|_| is_low_too);
            for height in [HEIGHT].into_iter().chain(low) {
                window.resize((width, height));
                settle(&mut window);
                // Another width may have no such control, or no room for it, which a page that doesn't scroll has none for.
                let shows = |window: &D| {
                    let mut own = window.app().drawn.iter();
                    own.any(|it| it.id == id && it.shown.height() > 1.0)
                };
                if !super::go(&mut window, &id) || !shows(&window) {
                    continue;
                }
                opened += 1;
                window.press(Key::Enter, Modifiers::NONE);
                settle(&mut window);
                let when = format!("{worn:?} at {width} by {height}, {id:?} open");
                let app = window.app();
                let (options, list) = drawn(app, &id);
                let list = list.unwrap_or_else(|| panic!("select: {when}: no list shows"));
                let is_inside = list.shown == list.rect;
                assert!(is_inside, "select: {when}: the list is at {:?}", list.rect);
                let mut own = app.drawn.iter();
                let own = own.find(|it| it.id == id && it.part == Part::Whole);
                let over = own.map_or(0.0, |own| {
                    let both = own.shown.cut(&list.rect);
                    both.height().min(both.width())
                });
                assert!(over <= 1.0, "select: {when}: the list covers its select");
                let active = app.active.as_ref().map(|(_, active)| *active);
                let is_shown = options
                    .iter()
                    .any(|(index, it)| Some(*index) == active && it.shown.top - it.rect.top < 1.0);
                assert!(is_shown, "select: {when}: {active:?} isn't in view");
                focus(&window, &when);
                super::stand(&mut window);
                fits(&window, width, &when);
                window.press(Key::Escape, Modifiers::NONE);
                settle(&mut window);
            }
        }
        assert!(opened > 0, "select: {worn:?}: {id:?} opened at no size");
        all += opened;
    }
    all
}
