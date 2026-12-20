//! What every component promises, whatever the backend: the rules, written once, for tests to run.
//!
//! [`keep`] opens a program again and again, uses it as a person would, and panics at the first rule that is
//! broken. A backend takes part by being a [`Driver`].

use crate::control::Told;
use crate::toolkit::{Drawn, is_text};
use crate::{
    App, Backend, Color, Control, Drag, Event, Field, Input, Job, Laid, Line, Many, Page, Point,
    ROOT, Rect, Shape, Style, Ui, Wheel, node_id,
};
use accesskit::{Node, NodeId};
use native_router::{Key, Modifiers, Place, Press, Role, route};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A window of a backend's, which shows a program and takes what a person does on the path the real one does.
///
/// What a person does between two frames comes in one batch, as after a slow frame.
pub trait Driver<A: App>: Sized {
    /// Opens one that is this wide and high.
    fn open(size: (f32, f32), app: Watched<A>) -> Self;
    /// Shows a frame.
    fn frame(&mut self);
    /// Makes it as wide and high as this.
    fn resize(&mut self, size: (f32, f32));
    /// A key goes down, as the system says it, which says it again and again for one that is held. One that
    /// types a letter types it.
    fn key(&mut self, key: Key, modifiers: Modifiers, is_down: bool);
    /// Tab is pressed, or with Shift.
    fn tab(&mut self, back: bool);
    /// Letters are typed.
    fn text(&mut self, text: &str);
    /// An input method composes a text, and Enter accepts it. The system passes that Enter on after the text.
    fn compose(&mut self, text: &str);
    /// The pointer goes to a place.
    fn point(&mut self, at: Point);
    /// The pointer's main button goes down or up at a place, or with Shift.
    fn button(&mut self, at: Point, shift: bool, is_down: bool);
    /// A finger touches a place, or leaves it.
    fn finger(&mut self, at: Point, is_down: bool);
    /// The wheel turns, or two fingers move.
    fn wheel(&mut self, by: Wheel);
    /// The program.
    fn app(&self) -> &Watched<A>;
    /// The program, to change.
    fn app_mut(&mut self) -> &mut Watched<A>;
    /// Reads what an accessibility tool has been told, as the system gets it.
    fn told<T>(&self, read: impl FnOnce(&Heard) -> T) -> T;

    /// Presses a key and lets go of it, with a frame after each.
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        for is_down in [true, false] {
            self.key(key, modifiers, is_down);
            self.frame();
        }
    }
    /// Clicks, with a frame between the button's two ways and after them.
    fn click(&mut self, at: Point) {
        self.point(at);
        for is_down in [true, false] {
            self.button(at, false, is_down);
            self.frame();
        }
    }
    /// Draws the pointer from a place to another with its button down, with a frame before it moves and one
    /// after it lets go.
    fn drag(&mut self, from: Point, to: Point) {
        self.point(from);
        self.button(from, false, true);
        self.frame();
        self.point(to);
        self.button(to, false, false);
        self.frame();
    }
}

/// What an accessibility tool knows.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// Every node it was ever told of, as it was told last.
    pub nodes: HashMap<NodeId, Node>,
    /// What has the focus.
    pub focus: Option<NodeId>,
}

impl Heard {
    /// Takes over what it's told.
    pub fn hear(&mut self, nodes: impl IntoIterator<Item = (NodeId, Node)>, focus: NodeId) {
        self.nodes.extend(nodes);
        self.focus = Some(focus);
    }

    /// Every node that can be reached from the window, or the name of one that can't be, or twice.
    fn reached(&self) -> Result<HashSet<NodeId>, String> {
        let mut reached = HashSet::new();
        let mut left = vec![ROOT];
        while let Some(id) = left.pop() {
            if !reached.insert(id) {
                return Err(format!("{id:?} is in two places"));
            }
            match self.nodes.get(&id) {
                Some(node) => left.extend(node.children()),
                None => return Err(format!("{id:?} is named as a child, and isn't told of")),
            }
        }
        Ok(reached)
    }
}

/// The widths that everything has to fit, from the narrowest phone to a wide screen.
const WIDTHS: [f32; 5] = [320.0, 390.0, 768.0, 1280.0, 2560.0];
const HEIGHT: f32 = 700.0;
/// The least contrast of a text with what is behind it.
const CONTRAST: f32 = 4.5;
/// The most time that nineteen frames in twenty take. Without optimizations there is ten times as much.
const FRAME: Duration = Duration::from_millis(if cfg!(debug_assertions) { 40 } else { 4 });
/// The most frames in which an accessibility tool is told of everything.
const PATIENCE: usize = 600;
const KEYS: [Key; 12] = [
    Key::Enter,
    Key::Space,
    Key::Escape,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::Char('x'),
];

/// What was found while the rules were kept.
#[derive(Clone, Copy, Debug, Default)]
pub struct Report {
    /// How many controls there are, and how many of them were not drawn.
    pub controls: usize,
    /// How many of them were not drawn, and were told of nonetheless.
    pub undrawn: usize,
    /// How many presses and clicks sent a command.
    pub sent: usize,
    /// What half of the frames took at most.
    pub median: Duration,
    /// What nineteen in twenty took at most.
    pub most: Duration,
}

/// Keeps every rule, or panics. `open` makes the program, light or dark.
///
/// # Panics
///
/// At the first rule that is broken.
pub fn keep<D: Driver<A>, A: App<Id: Debug>>(open: impl Fn(bool) -> A) -> Report {
    let mut report = Report::default();
    tab_goes_round::<D, A>(&open);
    for stop in 0..start::<D, A>(&open).app().page().stops() {
        let mut window = None;
        for key in KEYS {
            report.sent += key_sends_once::<D, A>(&open, &mut window, stop, key);
        }
    }
    fields_take_text::<D, A>(&open);
    report.sent += click_sends_once::<D, A>(&open);
    (report.controls, report.undrawn) = everything_is_told::<D, A>(&open);
    for dark in [false, true] {
        everything_fits::<D, A>(&open, dark);
    }
    (report.median, report.most) = frames_are_quick::<D, A>(&open);
    report
}

fn start<D: Driver<A>, A: App>(open: &impl Fn(bool) -> A) -> D {
    let mut window = D::open((WIDTHS[2], HEIGHT), Watched::new(open(false)));
    settle(&mut window);
    window
}

fn settle<A: App>(window: &mut impl Driver<A>) {
    for _ in 0..4 {
        window.frame();
    }
}

/// Where the focus is, which must be somewhere: on a control there is, and a tool has been told so.
fn focus<A: App<Id: Debug>>(window: &impl Driver<A>, after: &str) -> A::Id {
    let app = window.app();
    let Some(focus) = &app.focus else {
        panic!("focus: nowhere after {after}");
    };
    let is_there = app.page().place(focus).is_some();
    assert!(
        is_there,
        "focus: on {focus:?}, which is no stop, after {after}"
    );
    let told = window.told(|heard| heard.focus);
    assert!(
        told == Some(node_id(focus)),
        "focus: on {focus:?}, and a tool is told {told:?}, after {after}"
    );
    focus.clone()
}

/// Every stop, in the order they are declared in.
fn declared<I: Clone + PartialEq + Hash, C: Clone>(page: &Page<'_, I, C>) -> Vec<I> {
    let mut stops = Vec::new();
    for told in page.told() {
        match told {
            Told::Open(id, control) | Told::One(id, control) if control.stop => {
                stops.push(id.clone());
            }
            Told::List(_, many) => match many.stop() {
                Some(stop) => stops.push(many.id(stop)),
                None => stops.extend((0..many.count()).map(|index| many.id(index))),
            },
            _ => {}
        }
    }
    stops
}

/// Back, Tab stops once at each stop, against the order they are declared in, and comes round. Forward, it goes
/// to the next, or where the page sends it, and comes round too. What it stops at is in view and marked.
fn tab_goes_round<D: Driver<A>, A: App<Id: Debug>>(open: &impl Fn(bool) -> A) {
    let mut window = start::<D, A>(open);
    let first = focus(&window, "it opened");
    let count = window.app().page().stops();
    for back in [true, false] {
        let mut seen = vec![first.clone()];
        loop {
            let from = focus(&window, "Tab");
            let due = {
                let page = window.app().page();
                let stops = declared(&page);
                let place = stops.iter().position(|id| *id == from);
                let step = if back { stops.len() - 1 } else { 1 };
                let next = place.map(|place| stops[(place + step) % stops.len()].clone());
                let mut detours = page.detours.iter().filter(|_| !back);
                let detour = detours.find(|(own, _)| *own == from);
                detour.map(|(_, to)| to.clone()).or(next)
            };
            window.tab(back);
            settle(&mut window);
            let now = focus(&window, "Tab");
            assert!(
                due.as_ref() == Some(&now),
                "Tab: from {from:?} went to {now:?}, not to {due:?}"
            );
            let app = window.app();
            let is_drawn = |it: &Seen<A::Id>| it.id == now && it.shown.height() > 1.0;
            assert!(app.drawn.iter().any(is_drawn), "Tab: {now:?} isn't in view");
            assert!(app.is_marked, "Tab: {now:?} isn't marked");
            if now == first {
                break;
            }
            assert!(!seen.contains(&now), "Tab: stops twice at {now:?}");
            seen.push(now);
        }
        assert!(
            !back || seen.len() == count,
            "Tab: stops at {} of {count}",
            seen.len()
        );
    }
}

/// How many commands a press sends to the control with the focus, or `None` if the key isn't its own.
fn own<A: App>(page: &Page<'_, A::Id, A::Command>, focus: &A::Id, press: &Press) -> Option<usize> {
    let control = page.find(focus)?;
    let is_refused = control.refused.is_some();
    let place = Place {
        role: control.role,
        leave: None,
        hears_shortcuts: false,
    };
    let first = Press {
        repeated: false,
        ..*press
    };
    route(&first, &place, &[])?;
    let is_sent = !is_refused && route(press, &place, &[]).is_some();
    Some(usize::from(is_sent))
}

fn place<A: App>(window: &impl Driver<A>) -> Option<usize> {
    let app = window.app();
    app.focus.as_ref().and_then(|id| app.page().place(id))
}

fn start_at<D: Driver<A>, A: App>(open: &impl Fn(bool) -> A, stop: usize) -> D {
    let mut window = start::<D, A>(open);
    while place(&window) != Some(stop) {
        window.tab(true);
        window.frame();
    }
    settle(&mut window);
    window
}

/// A press sends what the control with the focus declares for it, once, and holding the key sends more only
/// where the control says so. Returns how often it did.
fn key_sends_once<D: Driver<A>, A: App<Id: Debug>>(
    open: &impl Fn(bool) -> A,
    known: &mut Option<D>,
    stop: usize,
    key: Key,
) -> usize {
    // The same window goes on until a key has taken the focus elsewhere.
    let last = known.take().filter(|window| place(window) == Some(stop));
    let mut window = last.unwrap_or_else(|| start_at(open, stop));
    let mut sent = 0;
    for repeated in [false, true, true] {
        let now = focus(&window, "Tab");
        let press = Press {
            repeated,
            ..key.into()
        };
        let before = window.app().ran;
        let due = own::<A>(&window.app().page(), &now, &press);
        // A key that isn't the control's own may be heard around it. Held, it goes on only where that is declared.
        let most = {
            let page = window.app().page();
            let mut around = page.around().filter(|known| known.repeated);
            usize::from(!repeated || around.any(|known| known.key == key))
        };
        window.key(key, Modifiers::NONE, true);
        settle(&mut window);
        let ran = window.app().ran - before;
        let what = if repeated { "holding" } else { "pressing" };
        assert!(
            due.map_or(ran <= most, |due| ran == due),
            "{what} {key:?} on {now:?} sent {ran} commands, not {due:?} or at most {most}"
        );
        focus(&window, &format!("{what} {key:?} on {now:?}"));
        sent += ran;
    }
    window.key(key, Modifiers::NONE, false);
    window.frame();
    *known = Some(window);
    sent
}

/// A field says what is typed into it, sends nothing for the Enter that accepts composed text, and sends once for
/// an Enter that comes with letters before it. See [`keep_backend`] for what it sends.
fn fields_take_text<D: Driver<A>, A: App<Id: Debug>>(open: &impl Fn(bool) -> A) {
    let stops = declared(&start::<D, A>(open).app().page());
    for (stop, id) in stops.iter().enumerate() {
        let mut window = start_at::<D, A>(open, stop);
        let control = window.app().page().find(id);
        let due = control.and_then(|control| {
            let is_usable = control.refused.is_none();
            is_text(&control.role).then_some(usize::from(is_usable))
        });
        let Some(due) = due else {
            continue;
        };
        for (text, is_composed) in [("typed", false), ("composed", true)] {
            if is_composed {
                window.compose(text);
            } else {
                window.text(text);
            }
            settle(&mut window);
            assert!(
                window.app().ran == 0,
                "text: {text:?} in {id:?} sent something"
            );
            window.told(|heard| {
                let said = heard.nodes.get(&node_id(id)).and_then(Node::value);
                assert!(
                    said.is_some_and(|said| said.contains(text)),
                    "accessibility: {text:?} is in {id:?}, and a tool is told {said:?}"
                );
            });
        }
        window.text("more");
        window.key(Key::Enter, Modifiers::NONE, true);
        settle(&mut window);
        let ran = window.app().ran;
        assert!(ran == due, "text: Enter in {id:?} sent {ran}, not {due}");
        focus(&window, "Enter");
    }
}

/// A click, and a finger's tap, send what the control on top declares, once, and wherever they land, the focus is
/// somewhere.
fn click_sends_once<D: Driver<A>, A: App<Id: Debug>>(open: &impl Fn(bool) -> A) -> usize {
    let mut window = start::<D, A>(open);
    let hit = |window: &D, at: Point| {
        let mut drawn = window.app().drawn.iter().rev();
        drawn.find(|it| it.shown.contains(at)).cloned()
    };
    let shown = window.app().drawn.iter().map(|it| it.shown);
    let shown = shown.filter(|shown| shown.width() > 1.0 && shown.height() > 1.0);
    let places = shown.map(|shown| shown.center());
    let places = places.filter_map(|at| Some((at, hit(&window, at)?)));
    let places: Vec<(Point, Seen<A::Id>)> = places.collect();
    let mut sent = 0;
    let both = places
        .into_iter()
        .flat_map(|it| [(it.clone(), false), (it, true)]);
    for ((at, first), is_finger) in both {
        // The same window goes on until a click has put something else there.
        let is_it = |now: Seen<A::Id>| now.id == first.id && now.key == first.key;
        if !hit(&window, at).is_some_and(is_it) {
            window = start::<D, A>(open);
        }
        let hit = first;
        let app = window.app();
        let page = app.page();
        // `None` where what a click does is for the program around the control to say.
        let Some(control) = page.find(&hit.id) else {
            panic!("{:?} is placed, and isn't declared", hit.id);
        };
        let due = match hit.key {
            Some(key) => own::<A>(&page, &hit.id, &key.into()),
            None => (control.role.click()).map(|_| usize::from(control.refused.is_none())),
        };
        drop(page);
        let before = app.ran;
        for is_down in [true, false] {
            if is_finger {
                window.finger(at, is_down);
            } else {
                window.point(at);
                window.button(at, false, is_down);
            }
            window.frame();
        }
        settle(&mut window);
        let ran = window.app().ran - before;
        let what = if is_finger { "tap" } else { "click" };
        assert!(
            due.map_or(ran <= 1, |due| ran == due),
            "a {what} on {:?} sent {ran} commands, not {due:?}",
            hit.id
        );
        focus(&window, &format!("a click on {:?}", hit.id));
        sent += ran;
    }
    for part in 0..24_u8 {
        let (column, row) = (f32::from(part % 4), f32::from(part / 4));
        let at = Point::new(WIDTHS[2] * (column + 0.5) / 4.0, HEIGHT * (row + 0.5) / 6.0);
        let before = focus(&window, "a click");
        let is_blank = hit(&window, at).is_none();
        window.click(at);
        settle(&mut window);
        let now = focus(&window, &format!("a click at {at:?}"));
        assert!(
            now == before || !is_blank,
            "focus: went from {before:?} to {now:?} by a click on nothing, at {at:?}"
        );
    }
    sent
}

/// An accessibility tool is told of every control, drawn or not, by a name, in the tree.
fn everything_is_told<D: Driver<A>, A: App<Id: Debug>>(
    open: &impl Fn(bool) -> A,
) -> (usize, usize) {
    let mut window = start::<D, A>(open);
    let mut missing = None;
    for _ in 0..PATIENCE {
        missing = window.told(|heard| untold(window.app(), heard));
        if missing.is_none() {
            break;
        }
        window.frame();
    }
    if let Some(missing) = missing {
        panic!("accessibility: {missing}");
    }
    let app = window.app();
    let page = app.page();
    let ids = controls(&page).into_iter().map(|(id, _)| id);
    let drawn: HashSet<NodeId> = app.drawn.iter().map(|it| node_id(&it.id)).collect();
    let stops: Vec<NodeId> = ids.map(|id| node_id(&id)).collect();
    let undrawn = stops.iter().filter(|id| !drawn.contains(id)).count();
    (stops.len(), undrawn)
}

/// Every control that does something.
fn controls<I: Clone + PartialEq + Hash, C: Clone>(page: &Page<'_, I, C>) -> Vec<(I, Control<C>)> {
    let mut all = Vec::new();
    for told in page.told() {
        match told {
            Told::Open(id, control) | Told::One(id, control) => {
                all.push((id.clone(), control.clone()))
            }
            Told::List(_, many) => all.extend(each(many)),
            Told::Close => {}
        }
    }
    all.retain(|(_, control)| control.stop || !matches!(control.role, Role::Inert));
    all
}

fn each<I, C>(many: &dyn Many<I, C>) -> impl Iterator<Item = (I, Control<C>)> {
    (0..many.count()).map(|index| (many.id(index), many.control(index)))
}

fn untold<A: App<Id: Debug>>(app: &Watched<A>, heard: &Heard) -> Option<String> {
    let reached = match heard.reached() {
        Ok(reached) => reached,
        Err(missing) => return Some(missing),
    };
    for (id, control) in controls(&app.page()) {
        let node = heard.nodes.get(&node_id(&id));
        let Some(node) = node.filter(|_| reached.contains(&node_id(&id))) else {
            return Some(format!("{id:?} isn't told of"));
        };
        if control.name.is_empty() || node.label() != Some(control.name.as_str()) {
            return Some(format!("{id:?} is called {:?}", node.label()));
        }
    }
    None
}

/// At every width, nothing is cut off at the side, every text can be told from what is behind it, and the
/// focus stays.
fn everything_fits<D: Driver<A>, A: App<Id: Debug>>(open: &impl Fn(bool) -> A, dark: bool) {
    let mut window = D::open((WIDTHS[4], HEIGHT), Watched::new(open(dark)));
    settle(&mut window);
    let before = focus(&window, "it opened");
    for width in WIDTHS {
        window.resize((width, HEIGHT));
        settle(&mut window);
        let app = window.app();
        let page = app.page();
        for it in &app.drawn {
            assert!(
                page.find(&it.id).is_some(),
                "width {width}: {:?} is placed, and isn't declared",
                it.id
            );
            let is_inside = it.rect.left >= -1.0 && it.rect.right <= width + 1.0;
            assert!(is_inside, "width {width}: {:?} is at {:?}", it.id, it.rect);
        }
        drop(page);
        let texts = app.marks.iter().filter_map(|mark| match mark {
            Mark::Text(text) => Some(text),
            _ => None,
        });
        let texts: Vec<&Painted> = texts.collect();
        assert!(!texts.is_empty(), "width {width}: no text shows");
        for Painted {
            text,
            rect,
            clip,
            inks,
            ..
        } in texts
        {
            if rect.top > clip.bottom || rect.bottom < clip.top {
                continue;
            }
            let is_inside = rect.left >= clip.left - 1.0 && rect.right <= clip.right + 1.0;
            assert!(
                is_inside,
                "width {width}: {text:?} at {rect:?} is cut off by {clip:?}"
            );
            for (ink, behind) in inks {
                let found = contrast(*ink, *behind);
                assert!(
                    found >= CONTRAST,
                    "dark {dark}: {text:?} has a contrast of {found:.1}, {ink:?} on {behind:?}"
                );
            }
        }
        assert!(
            focus(&window, "a new width") == before,
            "width {width}: the focus moved"
        );
    }
}

/// Frames take their time and no more while keys are held on each control, and while the width changes.
fn frames_are_quick<D: Driver<A>, A: App<Id: Debug>>(
    open: &impl Fn(bool) -> A,
) -> (Duration, Duration) {
    let mut window = start::<D, A>(open);
    let mut took = Vec::new();
    let stops = window.app().page().stops().min(6);
    for _ in 0..stops {
        for key in [Key::PageDown, Key::Down, Key::End, Key::Up, Key::Home] {
            for _ in 0..12 {
                window.key(key, Modifiers::NONE, true);
                window.frame();
                took.push(window.app().took);
            }
            window.key(key, Modifiers::NONE, false);
            window.frame();
        }
        window.tab(false);
        window.frame();
    }
    for step in 0..60_u8 {
        window.resize((WIDTHS[2] + f32::from(step) * 4.0, HEIGHT));
        window.frame();
        took.push(window.app().took);
    }
    took.sort();
    let at = |part: usize| took[(took.len() - 1) * part / 100];
    let (median, most) = (at(50), at(95));
    assert!(
        most <= FRAME,
        "time: one frame in twenty takes over {most:?}, not {FRAME:?}"
    );
    (median, most)
}

/// How far two colors are apart, as WCAG has it.
fn contrast(one: Color, other: Color) -> f32 {
    let light = |color: Color| {
        let part = |part: u8| {
            let part = f32::from(part) / 255.0;
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.0) + 0.7152 * part(color.1) + 0.0722 * part(color.2) + 0.05
    };
    let (one, other) = (light(one), light(other));
    one.max(other) / one.min(other)
}

/// Where a control was drawn.
#[derive(Clone, Debug)]
struct Seen<I> {
    id: I,
    rect: Rect,
    shown: Rect,
    key: Option<Key>,
}

/// Something that was painted.
pub enum Mark {
    /// A filled box, as much as shows of it.
    Fill(Rect, Color),
    /// A box's edge, and how wide it is.
    Edge(Rect, f32),
    /// A text.
    Text(Painted),
}

/// A text that was painted.
pub struct Painted {
    /// What it says.
    pub text: String,
    /// Where it is, and what was shown of the window then.
    pub rect: Rect,
    /// What was shown of the window.
    pub clip: Rect,
    /// Its lines, from its top left corner.
    pub lines: Vec<Line>,
    /// The color that all of it was painted in, where one was given.
    pub color: Option<Color>,
    /// Each color in it, and what is behind.
    inks: Vec<(Color, Color)>,
}

impl Painted {
    /// Each color that its letters were painted in.
    pub fn inks(&self) -> impl Iterator<Item = Color> {
        self.inks.iter().map(|(ink, _)| *ink)
    }
}

/// A program with eyes on it: what it ran and painted.
pub struct Watched<A: App> {
    /// The program.
    pub app: A,
    ran: usize,
    focus: Option<A::Id>,
    is_marked: bool,
    drawn: Vec<Seen<A::Id>>,
    marks: Vec<Mark>,
    copied: Option<String>,
    started: Instant,
    took: Duration,
}

impl<A: App> Watched<A> {
    /// Puts eyes on one.
    pub fn new(app: A) -> Self {
        Self {
            app,
            ran: 0,
            focus: None,
            is_marked: false,
            drawn: Vec::new(),
            marks: Vec::new(),
            copied: None,
            started: Instant::now(),
            took: Duration::ZERO,
        }
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&A::Id> {
        self.focus.as_ref()
    }

    /// Where each control was drawn, as much as shows of it, with the key a click there stands for.
    pub fn places(&self) -> impl Iterator<Item = (&A::Id, Rect, Option<Key>)> {
        self.drawn.iter().map(|it| (&it.id, it.shown, it.key))
    }

    /// What the last frame painted, in order, without what is in fields.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// What was put on the clipboard since this was asked last.
    pub fn take_copied(&mut self) -> Option<String> {
        self.copied.take()
    }
}

impl<A: App> App for Watched<A> {
    type Id = A::Id;
    type Command = A::Command;

    fn begin(&mut self, input: &Input, backend: &mut dyn Backend) {
        self.started = Instant::now();
        self.app.begin(input, backend);
    }

    fn page(&self) -> Page<'_, A::Id, A::Command> {
        self.app.page()
    }

    fn run(&mut self, command: A::Command, backend: &mut dyn Backend) {
        self.ran += 1;
        let mut eyes = Eyes::new(backend, Rect::default());
        self.app.run(command, &mut eyes);
        self.copied = eyes.copied.or(self.copied.take());
    }

    fn show(&mut self, ui: &mut Ui<'_, A::Id>) {
        let window = ui.window();
        let mut eyes = Eyes::new(&mut *ui.backend, window);
        let mut own = Ui::new(&mut *ui.toolkit, ui.input, &mut eyes);
        self.app.show(&mut own);
        self.marks = eyes.marks;
        self.copied = eyes.copied.or(self.copied.take());
        let toolkit = &mut *ui.toolkit;
        self.took = self.started.elapsed();
        self.focus.clone_from(&toolkit.focus);
        self.is_marked = toolkit.is_marked;
        let place = |it: &Drawn<A::Id>| Seen {
            id: it.id.clone(),
            rect: it.rect,
            shown: it.shown,
            key: it.key,
        };
        self.drawn = toolkit.drawn.iter().map(place).collect();
    }

    fn take_focus(&mut self) -> Option<A::Id> {
        self.app.take_focus()
    }

    fn focus_is(&mut self, id: &A::Id) {
        self.app.focus_is(id);
    }
}

/// Hands everything on to a backend, and remembers what was painted and copied.
struct Eyes<'a> {
    backend: &'a mut dyn Backend,
    clip: Rect,
    marks: Vec<Mark>,
    copied: Option<String>,
}

impl<'a> Eyes<'a> {
    fn new(backend: &'a mut dyn Backend, clip: Rect) -> Self {
        Self {
            backend,
            clip,
            marks: Vec::new(),
            copied: None,
        }
    }

    /// The color at a place, with all that was filled there so far.
    fn behind(&self, at: Point) -> Option<Color> {
        let fills = self.marks.iter().filter_map(|mark| match mark {
            Mark::Fill(rect, color) if rect.contains(at) => Some(*color),
            _ => None,
        });
        fills.reduce(|behind, color| over(color, behind))
    }
}

/// A color as it looks with another behind it.
fn over(color: Color, behind: Color) -> Color {
    let part = |color_part: u8, behind: u8| {
        let alpha = u32::from(color.3);
        let mixed = u32::from(color_part) * alpha + u32::from(behind) * (255 - alpha);
        u8::try_from(mixed / 255).unwrap_or(u8::MAX)
    };
    let Color(red, green, blue, _) = color;
    Color(
        part(red, behind.0),
        part(green, behind.1),
        part(blue, behind.2),
        behind.3,
    )
}

impl Backend for Eyes<'_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.backend.lay(job)
    }
    fn fonts(&self) -> u64 {
        self.backend.fonts()
    }
    fn clip(&mut self, rect: Rect) {
        self.clip = rect;
        self.backend.clip(rect);
    }
    fn fill(&mut self, rect: Rect, round: f32, color: Color) {
        self.marks.push(Mark::Fill(rect.cut(&self.clip), color));
        self.backend.fill(rect, round, color);
    }
    fn edge(&mut self, rect: Rect, round: f32, width: f32, color: Color) {
        self.marks.push(Mark::Edge(rect, width));
        self.backend.edge(rect, round, width, color);
    }
    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>) {
        let rect = Rect::sized(at, laid.width, laid.height);
        let first = Point::new(at.x + 1.0, at.y + laid.height.min(16.0) / 2.0);
        let behind = self.behind(first);
        let styles = laid.job.styles.iter();
        let inks = styles.map(|(_, style)| color.unwrap_or(style.color));
        self.marks.push(Mark::Text(Painted {
            text: laid.job.text.clone(),
            rect,
            clip: self.clip,
            lines: laid.lines().to_vec(),
            color,
            inks: behind.map_or(Vec::new(), |behind| {
                inks.map(|ink| (over(ink, behind), behind)).collect()
            }),
        }));
        self.backend.text(at, laid, color);
    }
    fn edit(
        &mut self,
        node: NodeId,
        field: Field<'_>,
        typed: Option<&[Event]>,
        drags: &[Drag],
    ) -> bool {
        self.backend.edit(node, field, typed, drags)
    }
    fn point(&mut self, shape: Shape) {
        self.backend.point(shape);
    }
    fn copy(&mut self, text: String) {
        self.copied = Some(text.clone());
        self.backend.copy(text);
    }
    fn wake_after(&mut self, time: Duration) {
        self.backend.wake_after(time);
    }
    fn close(&mut self) {
        self.backend.close();
    }
    fn tell(&mut self, nodes: Vec<(NodeId, Node)>, focus: NodeId) {
        self.backend.tell(nodes, focus);
    }
}

/// A field and a button, to keep [`keep_backend`] with.
#[derive(Default)]
pub struct Form {
    /// What is in the field.
    pub draft: String,
    /// What was sent, each time.
    pub sent: Vec<String>,
    /// What is laid out twice in each frame, and how long the two took.
    long: Option<Job>,
    took: Vec<[Duration; 2]>,
}

const DRAFT: u8 = 0;
const SEND: u8 = 1;
const INK: Style = Style {
    size: 15.0,
    line: 22.0,
    color: Color::new(0, 0, 0),
    code: false,
    strong: false,
    lean: false,
    under: false,
    strike: false,
};

impl App for Form {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        let (submit, urgent) = ((), ());
        page.add(DRAFT, Control::new("Draft", Role::Area { submit, urgent }));
        page.add(SEND, Control::button("Send", ()));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {
        self.sent.push(std::mem::take(&mut self.draft));
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, Color::new(255, 255, 255));
        ui.place(&SEND, Rect::new(10.0, 10.0, 90.0, 40.0));
        let field = Field {
            name: "Draft",
            text: &mut self.draft,
            rect: Rect::new(10.0, 60.0, 300.0, 160.0),
            style: INK,
            marks: (Color::new(200, 200, 255), INK.color),
            lines: true,
        };
        ui.edit(&DRAFT, field);
        if let Some(job) = &self.long {
            self.took.push([(); 2].map(|()| {
                let (job, started) = (job.clone(), Instant::now());
                ui.backend.lay(job);
                started.elapsed()
            }));
        }
    }
}

/// Keeps every rule that a backend has to fill and [`keep`] doesn't see, or panics. The two together are all
/// that a backend promises.
///
/// # Panics
///
/// At the first rule that is broken.
pub fn keep_backend<D: Driver<Form>>() {
    fields_take_text::<D, _>(&|_| Form::default());
    text_comes_in_order::<D>();
    the_same_text_is_laid_out_once::<D>();
}

/// Opens the form with the focus on the field.
fn form<D: Driver<Form>>(long: Option<Job>) -> D {
    let form = Form {
        long,
        ..Form::default()
    };
    let mut window = D::open((400.0, 300.0), Watched::new(form));
    settle(&mut window);
    window
}

/// Everything that was typed before a key is in the field when it's heard, and nothing after it, however much
/// comes at once.
fn text_comes_in_order<D: Driver<Form>>() {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let check = |window: &D, sent: &[&str], draft: &str, what: &str| {
        let form = &window.app().app;
        assert!(
            form.sent == sent && form.draft == draft,
            "text: {what} sent {:?} and left {:?}, not {sent:?} and {draft:?}",
            form.sent,
            form.draft
        );
    };
    let mut window = form::<D>(None);
    window.text("one");
    window.text(" two");
    window.key(Key::Enter, Modifiers::NONE, true);
    window.key(Key::Enter, Modifiers::NONE, false);
    window.text("three");
    settle(&mut window);
    check(&window, &["one two"], "three", "letters around Enter");

    let mut window = form::<D>(None);
    window.compose("\u{6771}\u{4eac}");
    settle(&mut window);
    check(&window, &[], "\u{6771}\u{4eac}", "composed text");

    let mut window = form::<D>(None);
    window.text("one");
    window.key(Key::Enter, shift, true);
    window.key(Key::Enter, shift, false);
    window.text("two");
    settle(&mut window);
    check(&window, &[], "one\ntwo", "Shift and Enter");

    let mut window = form::<D>(None);
    window.text("one");
    window.tab(false);
    window.text("two");
    window.tab(true);
    window.text("three");
    settle(&mut window);
    settle(&mut window);
    check(&window, &[], "onethree", "letters around Tab");
}

/// A component asks for its texts in every frame.
fn the_same_text_is_laid_out_once<D: Driver<Form>>() {
    let words = ["a word or so "; 4000].concat();
    let mut job = Job::new(words, INK);
    job.width = 300.0;
    let mut window = form::<D>(Some(job));
    window.frame();
    let took = &window.app().app.took;
    let first = took[0][0];
    let again = took.iter().skip(1).flatten().min().copied();
    let again = again.unwrap_or(Duration::MAX).min(took[0][1]);
    assert!(
        again * 5 < first,
        "time: a text takes {first:?} to lay out, and {again:?} the next time"
    );
}
