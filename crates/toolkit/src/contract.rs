//! What every component promises, whatever the backend: the rules, written once, for tests to run.
//!
//! [`keep`] opens a program again and again, uses it as a person would, and panics at the first rule that is
//! broken. A backend takes part by being a [`Driver`].

use crate::control::Told;
use crate::toolkit::Drawn;
use crate::{
    App, Backend, Color, Control, Field, Input, Job, Laid, Many, Page, Point, ROOT, Rect, Shape,
    Ui, node_id,
};
use accesskit::{Node, NodeId};
use native_router::{Key, Place, Press, Role, route};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A window of a backend's, which shows a program and takes what a person does on the path the real one does.
pub trait Driver<A: App> {
    /// Opens one that is this wide and high.
    fn open(size: (f32, f32), app: Watched<A>) -> Self;
    /// Shows a frame.
    fn frame(&mut self);
    /// Makes it as wide and high as this.
    fn resize(&mut self, size: (f32, f32));
    /// A key goes down, as the system says it, which says it again and again for one that is held.
    fn key(&mut self, key: Key, is_down: bool);
    /// Tab is pressed, or with Shift.
    fn tab(&mut self, back: bool);
    /// The pointer goes to a place, and its main button down or up there.
    fn button(&mut self, at: Point, is_down: bool);
    /// The program.
    fn app(&self) -> &Watched<A>;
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

/// Where the focus is, which must be somewhere: on a control there is, that a tool is told of.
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
    focus.clone()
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
            let due = window.app().page().next(&from, back);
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

/// A press sends what the control with the focus declares for it, once, and holding the key sends more only
/// where the control says so. Returns how often it did.
fn key_sends_once<D: Driver<A>, A: App<Id: Debug>>(
    open: &impl Fn(bool) -> A,
    known: &mut Option<D>,
    stop: usize,
    key: Key,
) -> usize {
    let place = |window: &D| {
        let app = window.app();
        app.focus.as_ref().and_then(|id| app.page().place(id))
    };
    // The same window goes on until a key has taken the focus elsewhere.
    let last = known.take().filter(|window| place(window) == Some(stop));
    let mut window = last.unwrap_or_else(|| {
        let mut window = start::<D, A>(open);
        while place(&window) != Some(stop) {
            window.tab(true);
            window.frame();
        }
        settle(&mut window);
        window
    });
    let mut sent = 0;
    for repeated in [false, true, true] {
        let now = focus(&window, "Tab");
        let press = Press {
            repeated,
            ..key.into()
        };
        let before = window.app().ran;
        let due = own::<A>(&window.app().page(), &now, &press);
        window.key(key, true);
        settle(&mut window);
        let ran = window.app().ran - before;
        let what = if repeated { "holding" } else { "pressing" };
        assert!(
            due.map_or(ran <= 1, |due| ran == due),
            "{what} {key:?} on {now:?} sent {ran} commands, not {due:?}"
        );
        focus(&window, &format!("{what} {key:?} on {now:?}"));
        sent += ran;
    }
    window.key(key, false);
    window.frame();
    *known = Some(window);
    sent
}

/// A click sends what the control declares, once, and wherever it lands, the focus is somewhere.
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
    for (at, first) in places {
        // The same window goes on until a click has put something else there.
        let is_it = |now: Seen<A::Id>| now.id == first.id && now.key == first.key;
        if !hit(&window, at).is_some_and(is_it) {
            window = start::<D, A>(open);
        }
        let hit = first;
        let app = window.app();
        let page = app.page();
        // `None` where what a click does is for the program around the control to say.
        let due = page.find(&hit.id).and_then(|control| match hit.key {
            Some(key) => own::<A>(&page, &hit.id, &key.into()),
            None => (control.role.click()).map(|_| usize::from(control.refused.is_none())),
        });
        drop(page);
        let before = app.ran;
        click(&mut window, at);
        let ran = window.app().ran - before;
        assert!(
            due.map_or(ran <= 1, |due| ran == due),
            "a click on {:?} sent {ran} commands, not {due:?}",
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
        click(&mut window, at);
        let now = focus(&window, &format!("a click at {at:?}"));
        assert!(
            now == before || !is_blank,
            "focus: went from {before:?} to {now:?} by a click on nothing, at {at:?}"
        );
    }
    sent
}

fn click<A: App>(window: &mut impl Driver<A>, at: Point) {
    window.button(at, true);
    window.frame();
    window.button(at, false);
    settle(window);
}

/// An accessibility tool is told of every control, drawn or not, by a name, in the tree.
fn everything_is_told<D: Driver<A>, A: App<Id: Debug>>(
    open: &impl Fn(bool) -> A,
) -> (usize, usize) {
    let mut window = start::<D, A>(open);
    let mut missing = None;
    for _ in 0..PATIENCE {
        missing = untold(window.app());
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

fn untold<A: App<Id: Debug>>(app: &Watched<A>) -> Option<String> {
    let mut all = controls(&app.page());
    // A field is told of by its backend, with the text in it.
    let is_field =
        |control: &Control<_>| matches!(control.role, Role::Area { .. } | Role::Field { .. });
    let fields = all.iter().filter(|(_, control)| is_field(control));
    let fields: HashSet<NodeId> = fields.map(|(id, _)| node_id(id)).collect();
    all.retain(|(_, control)| !is_field(control));
    let mut reached = HashSet::new();
    let mut left = vec![ROOT];
    while let Some(id) = left.pop() {
        if !reached.insert(id) {
            return Some(format!("{id:?} is in two places"));
        }
        match app.nodes.get(&id) {
            Some(node) => left.extend(node.children()),
            None if fields.contains(&id) => {}
            None => return Some(format!("{id:?} is named as a child, and isn't told of")),
        }
    }
    for (id, control) in all {
        let node = app.nodes.get(&node_id(&id));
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
        for it in &app.drawn {
            let is_inside = it.rect.left >= -1.0 && it.rect.right <= width + 1.0;
            assert!(is_inside, "width {width}: {:?} is at {:?}", it.id, it.rect);
        }
        assert!(!app.painted.is_empty(), "width {width}: no text shows");
        for Painted {
            text,
            rect,
            clip,
            inks,
        } in &app.painted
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
                window.key(key, true);
                window.frame();
                took.push(window.app().took);
            }
            window.key(key, false);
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

/// A text that was painted, with each color in it and what is behind.
struct Painted {
    text: String,
    rect: Rect,
    clip: Rect,
    inks: Vec<(Color, Color)>,
}

/// A program with eyes on it: what it ran, painted, and told.
pub struct Watched<A: App> {
    /// The program.
    pub app: A,
    ran: usize,
    focus: Option<A::Id>,
    is_marked: bool,
    drawn: Vec<Seen<A::Id>>,
    painted: Vec<Painted>,
    nodes: HashMap<NodeId, Node>,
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
            painted: Vec::new(),
            nodes: HashMap::new(),
            started: Instant::now(),
            took: Duration::ZERO,
        }
    }

    /// Where each control was drawn, as much as shows of it, with the key a click there stands for.
    pub fn places(&self) -> impl Iterator<Item = (&A::Id, Rect, Option<Key>)> {
        self.drawn.iter().map(|it| (&it.id, it.shown, it.key))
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
        self.app.run(command, backend);
    }

    fn show(&mut self, ui: &mut Ui<'_, A::Id>) -> Vec<A::Command> {
        let window = ui.window();
        let mut eyes = Eyes {
            backend: &mut *ui.backend,
            clip: window,
            fills: Vec::new(),
            painted: Vec::new(),
        };
        let mut own = Ui::new(&mut *ui.toolkit, ui.input, &mut eyes);
        let asked = self.app.show(&mut own);
        self.painted = eyes.painted;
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
        self.nodes.extend(toolkit.told.clone());
        self.nodes.extend(toolkit.nodes.iter().cloned());
        asked
    }

    fn take_focus(&mut self) -> Option<A::Id> {
        self.app.take_focus()
    }

    fn focus_is(&mut self, id: &A::Id) {
        self.app.focus_is(id);
    }
}

/// Hands everything on to a backend, and remembers what was painted.
struct Eyes<'a> {
    backend: &'a mut dyn Backend,
    clip: Rect,
    fills: Vec<(Rect, Color)>,
    painted: Vec<Painted>,
}

impl Backend for Eyes<'_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.backend.lay(job)
    }
    fn fonts(&self) -> u64 {
        self.backend.fonts()
    }
    fn darken(&mut self, is_dark: bool) {
        self.backend.darken(is_dark);
    }
    fn clip(&mut self, rect: Rect) {
        self.clip = rect;
        self.backend.clip(rect);
    }
    fn fill(&mut self, rect: Rect, round: f32, color: Color) {
        self.fills.push((rect.cut(&self.clip), color));
        self.backend.fill(rect, round, color);
    }
    fn edge(&mut self, rect: Rect, round: f32, width: f32, color: Color) {
        self.backend.edge(rect, round, width, color);
    }
    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>) {
        let rect = Rect::sized(at, laid.width, laid.height);
        let first = Point::new(at.x + 1.0, at.y + laid.height.min(16.0) / 2.0);
        let mut fills = self.fills.iter().rev();
        let behind = fills.find(|(rect, _)| rect.contains(first));
        let styles = laid.job.styles.iter();
        let inks = styles.map(|(_, style)| color.unwrap_or(style.color));
        self.painted.push(Painted {
            text: laid.job.text.clone(),
            rect,
            clip: self.clip,
            inks: behind.map_or(Vec::new(), |(_, behind)| {
                inks.map(|ink| (ink, *behind)).collect()
            }),
        });
        self.backend.text(at, laid, color);
    }
    fn edit(&mut self, field: Field<'_>) -> bool {
        self.backend.edit(field)
    }
    fn point(&mut self, shape: Shape) {
        self.backend.point(shape);
    }
    fn copy(&mut self, text: String) {
        self.backend.copy(text);
    }
    fn wake(&mut self) {
        self.backend.wake();
    }
    fn close(&mut self) {
        self.backend.close();
    }
    fn tell(&mut self, nodes: Vec<(NodeId, Node)>, focus: NodeId) {
        self.backend.tell(nodes, focus);
    }
}
