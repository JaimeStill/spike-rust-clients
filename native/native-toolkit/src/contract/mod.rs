//! What every component promises, whatever the backend: the rules, written once, for tests to run.
//!
//! Each opens a program again and again, uses it as a person would, and panics at the first rule that is broken. A
//! backend takes part by being a [`Driver`]. The rules are of four kinds, by what can break them:
//!
//! - [`keep_page`]: what the page and the toolkit decide, whatever draws it: Tab's order, what a key or a click sends,
//!   what is covered. A screen keeps these once for each state of it, on one backend.
//! - [`keep_drawn`]: what comes of it on a backend: what fits, contrast, what shows the focus, what a tool is told, and
//!   rest. A screen keeps these on each backend.
//! - [`keep_low`]: what a person finds in a low window with the largest text. A screen keeps it on each backend, and names
//!   the faults it is known to have.
//! - [`keep_pace`]: how long its frames take. That measures the machine, so it's a stress test, in release.
//!
//! A backend may also break the first kind, by how it hands on a key, a click, or a lost window. That shows on any
//! program that has every kind of control, so a small one keeps both kinds on each backend, by [`keep`], beside what
//! [`keep_backend`] asks.

mod cover;
mod covered;
mod form;
mod low;
mod screen;
mod select;
mod view;

pub use form::{Act, Form, keep_backend};
pub use screen::{Area, Ink, Letters, Out};

use crate::adapter::{HeardNode, Listener, Update};
use crate::control::{Entry, option_id};
use crate::places::{Drawn, Part};
use crate::{
    App, Backend, Budget, Color, Control, Doing, Edited, Effect, Field, FileList, Files, Input,
    Job, Laid, Line, Many, NoFiles, Page, Paint, Path, Picture, Point, ROOT, Rect, Shape, Stop,
    Style, Ui, WebAddress, Wheel, focus_node, node_id,
};
use native_controls::aria::{Action, NodeId};
use native_controls::{Key, Kind, Modifiers, Place, Press, route};
use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};
use view::View;

/// A window of a backend's, which shows a program and takes what a person does on the path the real one does.
///
/// What a person does between two frames comes in one batch, as after a slow frame.
pub trait Driver<A: App>: Sized {
    /// Whether its fields take the keys of a Mac.
    const MAC: bool = cfg!(target_os = "macos");
    /// The key that is held for a command: Command on a Mac, and Control elsewhere.
    const COMMAND: Modifiers = Keys::of(Self::MAC).command;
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
    /// The person goes back or forward among the places they have been, by the keys that the system has for it or by
    /// a mouse's button.
    fn travel(&mut self, back: bool, by_key: bool);
    /// Letters are typed.
    fn text(&mut self, text: &str);
    /// An input method composes a text, and Enter accepts it. The system passes that Enter on after the text.
    fn compose(&mut self, text: &str);
    /// The pointer goes to a place.
    fn point(&mut self, at: Point);
    /// The pointer's main button goes down or up at a place, or with Shift.
    fn button(&mut self, at: Point, shift: bool, is_down: bool);
    /// The window goes behind another while the button is down, and the system never says that it goes up.
    fn lose(&mut self);
    /// A finger touches a place, or leaves it.
    fn finger(&mut self, at: Point, is_down: bool);
    /// The wheel turns, or two fingers move.
    fn wheel(&mut self, by: Wheel);
    /// An accessibility tool asks for something to be done with a node.
    fn ask(&mut self, action: Action, node: NodeId);
    /// Backspace is pressed, or Delete, or either with the key that means a whole word.
    fn erase(&mut self, back: bool, word: bool);
    /// The program.
    fn app(&self) -> &Watched<A>;
    /// The program, to change.
    fn app_mut(&mut self) -> &mut Watched<A>;
    /// Reads what an accessibility tool has been told, as the system gets it.
    fn told<T>(&self, read: impl FnOnce(&Heard) -> T) -> T;
    /// What the last frame put on the screen, in order, as whatever draws it is told. It comes from the far side
    /// of the backend: the program's side of it is in [`Watched::marks`].
    fn screen(&self) -> Vec<Out>;
    /// How long after the last frame the window shows the next by itself, or `None` while it rests.
    fn wakes(&self) -> Option<Duration>;
    /// The pointer's shape after the last frame, where it's a special one.
    fn shape(&self) -> Option<Shape>;
    /// What was put on the system's clipboard since this was asked last.
    fn copied(&mut self) -> Option<String>;
    /// The page last opened in the person's browser, which is then forgotten. Nothing opens.
    fn visited(&mut self) -> Option<String>;
    /// Files pass over the window, or are dropped there, as the system says it, on the path that they have come to the
    /// window by once the disk has said what they are.
    fn files(&mut self, files: Files);
    /// The system's dialog answers an ask: the one that opened a dialog as the first since the window opened, by 0, and so
    /// on.
    fn answer(&mut self, ask: usize, files: Result<FileList, NoFiles>);
    /// The titles by which dialogs were opened to pick files since this was asked last, and `None` for each that was
    /// closed by the program. No dialog opens.
    fn picks(&mut self) -> Vec<Option<String>>;
    /// Whether the window was told to close.
    fn is_closed(&self) -> bool;
    /// Counts what each frame has for work that can wait by `budget`, from the next frame on. A driver opens with
    /// [`budget`], in steps.
    fn set_budget(&mut self, budget: Budget);
    /// Whether two texts are one that was laid out once and kept.
    fn is_kept(one: &Laid, other: &Laid) -> bool;

    /// Whether the window asks for no frame by itself.
    fn is_resting(&self) -> bool {
        self.wakes().is_none_or(|time| time >= LONG)
    }
    /// Shows frames until the window rests.
    ///
    /// # Panics
    ///
    /// If it never does.
    fn rest(&mut self) {
        for _ in 0..PATIENCE {
            if self.is_resting() {
                return;
            }
            self.frame();
        }
        panic!("rest: it still asks for frames after {PATIENCE}");
    }
    /// Presses a key and lets go of it, with a frame after each.
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        for is_down in [true, false] {
            self.key(key, modifiers, is_down);
            self.frame();
        }
    }
    /// Selects all there is, by the system's own key for it. A test presses no such key by hand, which another system
    /// takes otherwise; `scripts/check/keys.sh` refuses one that does.
    fn select_all(&mut self) {
        self.press(Key::Char('a'), Self::COMMAND);
    }
    /// Copies what is selected, by the system's own key for it, and returns what that put on the clipboard.
    fn copy(&mut self) -> Option<String> {
        self.copied();
        self.press(Key::Char('c'), Self::COMMAND);
        self.copied()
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

/// What a system's fields take for what others use other keys for.
#[derive(Clone, Copy, Debug)]
pub struct Keys {
    /// Held with an arrow, it moves by a word.
    pub word: Modifiers,
    /// Held with a letter, it copies, cuts, and selects everything.
    pub command: Modifiers,
    /// Goes to the start of the text.
    pub start: (Key, Modifiers),
    /// Goes to its end.
    pub end: (Key, Modifiers),
    /// Goes to the start of the line, as Home does.
    pub line: (Key, Modifiers),
}

impl Keys {
    /// Those of a Mac, or of any other system.
    pub const fn of(is_mac: bool) -> Self {
        const NONE: Modifiers = Modifiers::NONE;
        let (control, alt, meta) = (true, true, true);
        if is_mac {
            let command = Modifiers { meta, ..NONE };
            Self {
                word: Modifiers { alt, ..NONE },
                command,
                start: (Key::Up, command),
                end: (Key::Down, command),
                line: (Key::Left, command),
            }
        } else {
            let command = Modifiers { control, ..NONE };
            Self {
                word: command,
                command,
                start: (Key::Home, command),
                end: (Key::End, command),
                line: (Key::Home, NONE),
            }
        }
    }
}

/// What an accessibility tool knows.
#[derive(Debug)]
pub struct Heard {
    /// The same, as the system's own library has it, unless a test measures memory.
    listener: Option<Listener>,
    /// Every node it was ever told of, as the backend handed it over last.
    pub nodes: HashMap<NodeId, HeardNode>,
    /// What has the focus.
    pub focus: Option<NodeId>,
    /// How many nodes it has been sent, over every update: what the system's adapter has had to read.
    pub sent: usize,
    /// How long taking all that over, and checking it, took: a test's own time, and no part of a frame that is measured.
    pub spent: Duration,
}

impl Default for Heard {
    fn default() -> Self {
        Self {
            listener: Some(Listener::default()),
            nodes: HashMap::new(),
            focus: None,
            sent: 0,
            spent: Duration::ZERO,
        }
    }
}

impl Heard {
    /// Keeps no tree of AccessKit's from here on, which takes more than what a test of memory measures.
    pub fn keep_no_tree(&mut self) {
        self.listener = None;
    }

    /// What the system's adapter has announced, in order: each live node's name as it came or changed, and nothing of the
    /// first tree it was given.
    pub fn announced(&self) -> &[String] {
        self.listener.as_ref().map_or(&[], Listener::announced)
    }

    /// Takes over what it's told, and forgets what is in the tree no more, as the system does.
    ///
    /// # Panics
    ///
    /// If it's told of a node that isn't in the tree, or not of one that is. The system ends the program for it.
    pub fn hear(&mut self, update: &Update) {
        let began = Instant::now();
        // What is wrong is said by name here, before AccessKit panics over it.
        self.take_over(update);
        if let Some(listener) = &mut self.listener {
            listener.hear(update);
        }
        self.spent += began.elapsed();
    }

    fn take_over(&mut self, update: &Update) {
        self.focus = Some(update.focus());
        if !self.nodes.contains_key(&ROOT) {
            // What was there before the toolkit had said anything is the backend's own.
            self.nodes.clear();
        }
        let mut told = Vec::new();
        let mut named = HashSet::new();
        let mut is_less = false;
        for (id, node) in update.nodes() {
            self.sent += 1;
            let old = self.nodes.get(&id);
            is_less |= old.is_some_and(|old| {
                let now: HashSet<_> = node.children.iter().collect();
                old.children.iter().any(|child| !now.contains(child))
            });
            named.extend(node.children.iter().copied());
            told.push((id, old.is_some()));
            self.nodes.insert(id, node);
        }
        if !self.nodes.contains_key(&ROOT) {
            return;
        }
        for &(id, was_there) in &told {
            let is_there = was_there || id == ROOT || named.contains(&id);
            assert!(
                is_there,
                "accessibility: {id:?} is told of, and isn't in the tree"
            );
        }
        for id in named {
            let is_there = self.nodes.contains_key(&id);
            assert!(
                is_there,
                "accessibility: {id:?} is in the tree, and isn't told of"
            );
        }
        // Looking through all of it takes long, and is needed only where something was taken out.
        if is_less {
            let reached = self.reached();
            let reached = reached.unwrap_or_else(|fault| panic!("accessibility: {fault}"));
            for (id, _) in told {
                // AccessKit forgets it with what it was in, or not, by the order of the update's nodes, and ends the program
                // over it then or at the next update.
                assert!(
                    reached.contains(&id),
                    "accessibility: {id:?}, a {:?}, is told of as what it was in goes",
                    self.nodes[&id].role
                );
            }
            self.nodes.retain(|id, _| reached.contains(id));
        }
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
                Some(node) => left.extend(node.children.iter().copied()),
                None => return Err(format!("{id:?} is named as a child, and isn't told of")),
            }
        }
        Ok(reached)
    }
}

/// The widths that everything has to fit, from the narrowest phone to a wide screen.
const WIDTHS: [f32; 6] = [320.0, 390.0, 768.0, 420.0, 1280.0, 2560.0];
const HEIGHT: f32 = 700.0;
/// The least contrast of a text with what is behind it.
const CONTRAST: f32 = 4.5;
/// The least of a control's that can't be used now, which WCAG 1.4.3 asks nothing of: enough to be read still.
const REFUSED: f32 = 3.0;
/// The most time that nineteen frames in twenty take, in release: what a person feels.
pub const FRAME: Duration = Duration::from_millis(4);
/// The most frames in which an accessibility tool is told of everything, and the window comes to rest.
const PATIENCE: usize = 600;
/// How long a stress test lets a frame, or what a person waits for, take: the `gate` itself where a person runs it, which
/// alone proves the gate, a promise about their own machine. Where `CI` is set it is twice that: a shared runner is
/// slower by as much as it likes, and the test guards against growth there. Every test that holds a time asks this, which
/// prints what it holds.
pub fn time_limit(gate: Duration) -> Duration {
    let is_shared = is_shared(std::env::var("CI").ok().as_deref());
    let limit = limit_on(is_shared, gate);
    let what = if is_shared {
        "twice the gate, on a shared runner"
    } else {
        "the gate itself"
    };
    eprintln!("held to {limit:?}, {what}");
    limit
}

/// Whether `CI` says so: runners set it to `true` or `1`, and a person may have it say no.
fn is_shared(ci: Option<&str>) -> bool {
    ci.is_some_and(|ci| !matches!(ci.to_ascii_lowercase().as_str(), "" | "false" | "0"))
}

fn limit_on(is_shared: bool, gate: Duration) -> Duration {
    if is_shared { gate * 2 } else { gate }
}

/// What a test's window does of the work that can wait in each frame, in steps, such as rows measured. Counted in
/// steps and not in time, so that the frames it takes, and so whether it rests within `PATIENCE`, depend on the work
/// alone, and not on the machine or the build (issue 65): 5,000 rows rest in about 160 frames. The rule on how long a
/// frame takes counts in time, as a person's window does.
pub const STEPS: usize = 32;

/// The budget a [`Driver`] gives its window, counted in steps.
pub fn budget() -> Budget {
    Budget::steps(STEPS)
}
/// What is so far off that the window counts as resting.
const LONG: Duration = Duration::from_secs(1);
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

/// How a program is to look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Light on dark.
    pub dark: bool,
    /// With the largest text that a person can choose.
    pub large: bool,
}

/// What was found while the page's rules were kept.
#[derive(Clone, Copy, Debug, Default)]
pub struct Used {
    /// How many presses and clicks sent a command.
    pub sent: usize,
    /// How many clicks were compared with the key for the same, and sent the same.
    pub alike: usize,
}

/// What was found while the rules of what is drawn were kept.
#[derive(Clone, Copy, Debug, Default)]
pub struct Told {
    /// How many controls there are.
    pub controls: usize,
    /// How many of them were not drawn, and were told of nonetheless.
    pub undrawn: usize,
    /// How many lists of selects were opened and looked at, at one size or another.
    pub lists: usize,
}

/// How long frames took.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    /// What half of them took at most.
    pub median: Duration,
    /// What nineteen in twenty took at most.
    pub most: Duration,
}

/// The width that a window has where a test names none.
pub const WIDTH: f32 = WIDTHS[2];

/// Keeps the page's rules and those of what is drawn, or panics. `open` makes the program, to look as it's told.
///
/// # Panics
///
/// At the first rule that is broken.
pub fn keep<D, A>(open: impl Fn(Look) -> A) -> (Used, Told)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let used = keep_page::<D, A>(WIDTH, &open);
    (used, keep_drawn::<D, A>(WIDTH, open))
}

/// Keeps the rules that hold whatever draws the page, in a window this wide, or panics.
///
/// # Panics
///
/// At the first rule that is broken.
pub fn keep_page<D, A>(width: f32, open: impl Fn(Look) -> A) -> Used
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let open = Open { app: &open, width };
    let mut used = Used::default();
    tab_goes_round::<D, A>(&open);
    used.sent += keys_send_once::<D, A>(&open);
    fields_take_text::<D, A>(&open);
    used.sent += click_sends_once::<D, A>(&open);
    used.alike = covered::a_click_is_its_key::<D, A>(&open);
    letters_that_are_commands_type_nothing::<D, A>(&open);
    covered::nothing_reaches_what_is_covered::<D, A>(&open);
    covered::a_lost_release_ends_it::<D, A>(&open);
    used.alike += select::a_list_takes_what_is_done_on_it::<D, A>(&open);
    used
}

/// Keeps the rules of what a backend draws and tells of a page, in a window that starts this wide, or panics.
///
/// # Panics
///
/// At the first rule that is broken.
pub fn keep_drawn<D, A>(width: f32, open: impl Fn(Look) -> A) -> Told
where
    D: Driver<A>,
    A: App<Id: Debug>,
{
    let open = Open { app: &open, width };
    tab_shows_each_stop::<D, A>(&open);
    let mut told = everything_is_told::<D, A>(&open);
    for (dark, large) in [(false, false), (true, false), (false, true)] {
        everything_fits::<D, A>(&open, Look { dark, large });
        told.lists += select::a_list_fits::<D, A>(&open, Look { dark, large });
    }
    rest_is_rest::<D, A>(&open);
    a_key_marks_the_focus::<D, A>(&open);
    told
}

pub use low::{overlaps, shows_whole};

/// Keeps the rules of a window of 390 by 500 with the largest text, or panics: whatever Tab comes to shows whole, but for
/// what is higher than its view ([`shows_whole`]), and nothing lies over what can be pressed or stands beside it
/// ([`overlaps`], which says what it can't see). Returns how many stops it looked at.
///
/// `known` names the faults that the page is known to have, each as the panic names it, so that a new one fails, and one
/// that is mended has to be struck from the list.
///
/// # Panics
///
/// If there is a fault that isn't known, or a known one is gone.
pub fn keep_low<D, A>(open: impl Fn(Look) -> A, known: &[&str]) -> usize
where
    D: Driver<A>,
    A: App<Id: Debug>,
{
    let (looked, faults) = low::faults::<D, A>(&Open {
        app: &open,
        width: WIDTHS[1],
    });
    let new = faults.iter().filter(|it| !known.contains(&it.0.as_str()));
    let new: Vec<String> = new
        .map(|(fault, how)| format!("{fault}\n    {how}"))
        .collect();
    let gone: Vec<_> = known
        .iter()
        .filter(|it| !faults.contains_key(**it))
        .collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "low: in a window of 390 by 500 with the largest text\n  {}\n  known, and mended: {gone:?}",
        new.join("\n  ")
    );
    looked
}

/// Keeps the pace of the frames in a window this wide, or panics. It measures time, so it's for stress tests, in
/// release: nothing of a debug build's pace is a person's.
///
/// # Panics
///
/// If one frame in twenty takes longer than the [`time_limit`] of 4 ms.
pub fn keep_pace<D, A>(width: f32, open: impl Fn(Look) -> A) -> Pace
where
    D: Driver<A>,
    A: App<Id: Debug>,
{
    frames_are_quick::<D, A>(&Open { app: &open, width })
}

/// What makes the program, and how wide its window is at first.
struct Open<'a, A> {
    app: &'a dyn Fn(Look) -> A,
    width: f32,
}

fn start<D: Driver<A>, A: App>(open: &Open<'_, A>) -> D {
    let app = Watched::new((open.app)(Look::default()));
    let mut window = D::open((open.width, HEIGHT), app);
    settle(&mut window);
    window
}

/// Shows frames until the window rests for two in a row, and four at most: a list goes on for longer with what can wait.
/// The second shows what a backend held back without asking for the frame to give it in, so that a rule that nothing is
/// sent sees it sent.
fn settle<A: App>(window: &mut impl Driver<A>) {
    let mut has_rested = false;
    for _ in 0..4 {
        window.frame();
        let is_resting = window.is_resting();
        if is_resting && has_rested {
            return;
        }
        has_rested = is_resting;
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
        "focus: on {focus:?}, which can't have it, after {after}"
    );
    let told = window.told(|heard| heard.focus);
    let control = app.page().find(focus);
    let due = match &app.active {
        // It is on the active option of an open list.
        Some((id, active)) if id == focus => option_id(id, *active),
        _ => focus_node(focus, control.as_ref()),
    };
    assert!(
        told == Some(due),
        "focus: on {focus:?}, and a tool is told {told:?}, after {after}"
    );
    focus.clone()
}

/// Every stop, in the order they are declared in.
fn declared<I: Clone + PartialEq + Hash, C: Clone>(page: &Page<'_, I, C>) -> Vec<I> {
    let mut stops = Vec::new();
    for entry in page.entries() {
        match entry {
            Entry::Open(id, control) | Entry::One(id, control)
                if control.stop == Stop::Tab && !page.covers(id) =>
            {
                stops.push(id.clone());
            }
            Entry::List(_, many) if many.count() > 0 && page.covers(&many.id(0)) => {}
            Entry::List(_, many) => match many.stop() {
                Some(stop) => stops.push(many.id(stop)),
                None => stops.extend((0..many.count()).map(|index| many.id(index))),
            },
            _ => {}
        }
    }
    stops
}

/// Back, Tab stops once at each stop, against the order they are declared in, and comes round. Forward, it goes
/// to the next, or where the page sends it, and comes round too.
fn tab_goes_round<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    let mut window = start::<D, A>(open);
    if !has_stop(&window, &focus(&window, "it opened")) {
        // The program may start on a heading, which Tab passes by.
        window.tab(true);
        settle(&mut window);
    }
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

/// Tab, either way, has what it stops at in view, marked, and with an edge around it on the screen; back, it stops at
/// each stop there is.
fn tab_shows_each_stop<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    let mut window = start::<D, A>(open);
    let count = window.app().page().stops();
    for back in [true, false] {
        let mut seen = Vec::new();
        for _ in 0..count {
            let from = focus(&window, "Tab");
            window.tab(back);
            settle(&mut window);
            let now = focus(&window, "Tab");
            assert!(count == 1 || now != from, "Tab: it stays at {from:?}");
            let app = window.app();
            let is_drawn = |it: &Seen<A::Id>| it.id == now && it.shown.height() > 1.0;
            assert!(app.drawn.iter().any(is_drawn), "Tab: {now:?} isn't in view");
            assert!(app.is_marked, "Tab: {now:?} isn't marked");
            look(&window, "Tab");
            assert!(
                has_ring(app, &now),
                "Tab: nothing on the screen shows that {now:?} has the focus"
            );
            seen.push(now);
        }
        let stops = declared(&window.app().page());
        let missed = stops.iter().find(|stop| !seen.contains(stop));
        assert!(!back || missed.is_none(), "Tab: never at {missed:?}");
    }
}

/// The least width of the edge that shows where the focus is, and how far from its control that may be.
const RING: (f32, f32) = (1.5, 6.0);

/// Whether an edge was painted around a control, or around the part of it that is chosen, and shows.
fn has_ring<A: App>(app: &Watched<A>, id: &A::Id) -> bool {
    let near = |one: f32, other: f32| (one - other).abs() <= RING.1;
    let mut marks = app.marks.iter().enumerate();
    marks.any(|(place, mark)| {
        let Mark::Edge(edge, width, color, clip) = mark else {
            return false;
        };
        let shown = edge.cut(clip);
        let is_there = shown.width() > 1.0 && shown.height() > 1.0;
        let hides = |over: &Mark| match over {
            Mark::Fill(rect, color) => color.3 == 255 && rect.cut(&shown) == shown,
            _ => false,
        };
        let is_around = |it: &Seen<A::Id>| {
            let sides = [
                (edge.left, it.rect.left),
                (edge.top, it.rect.top),
                (edge.right, it.rect.right),
                (edge.bottom, it.rect.bottom),
            ];
            it.id == *id && sides.into_iter().all(|(one, other)| near(one, other))
        };
        *width >= RING.0
            && color.3 == 255
            && is_there
            && !app.marks[place + 1..].iter().any(hides)
            && app.drawn.iter().any(is_around)
    })
}

/// How many commands a press sends to the control with the focus, or `None` if the key isn't its own.
fn own<A: App>(page: &Page<'_, A::Id, A::Command>, focus: &A::Id, press: &Press) -> Option<usize> {
    let control = page.find(focus)?;
    let is_refused = control.refused.is_some();
    let place = Place {
        kind: control.kind,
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

/// Whether Tab stops at a control.
fn has_stop<A: App>(window: &impl Driver<A>, id: &A::Id) -> bool {
    let control = window.app().page().find(id);
    control.is_some_and(|control| control.stop == Stop::Tab)
}

/// Every stop of the window as it is now.
fn stops<A: App>(window: &impl Driver<A>) -> Vec<A::Id> {
    declared(&window.app().page())
}

/// Sends the focus to a control, and says whether it got there. That Tab does too is [`tab_goes_round`]'s to show.
fn go<A: App>(window: &mut impl Driver<A>, to: &A::Id) -> bool {
    window.app_mut().goes = Some(to.clone());
    settle(window);
    window.app().focus.as_ref() == Some(to)
}

fn start_at<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>, stop: &A::Id) -> D {
    let mut window = start::<D, A>(open);
    assert!(go(&mut window, stop), "focus: never comes to {stop:?}");
    window
}

/// At each stop, each key sends what [`key_sends_once`] says. Returns how often one did.
fn keys_send_once<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> usize {
    let all = stops(&start::<D, A>(open));
    let mut sent = 0;
    for stop in &all {
        let mut window = start_at::<D, A>(open, stop);
        for key in KEYS {
            // The same window goes on while the page has the same stops, and the focus can go back to this one.
            let is_same = window.app().focus.as_ref() == Some(stop) || go(&mut window, stop);
            if !is_same || stops(&window) != all {
                window = start_at(open, stop);
            }
            sent += key_sends_once(&mut window, key);
        }
    }
    sent
}

/// A press sends what the control with the focus declares for it, once, and holding the key sends more only
/// where the control says so. Returns how often it did.
fn key_sends_once<A: App<Id: Debug>>(window: &mut impl Driver<A>, key: Key) -> usize {
    let mut sent = 0;
    for repeated in [false, true, true] {
        let now = focus(window, "Tab");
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
        settle(window);
        let ran = window.app().ran - before;
        let what = if repeated { "holding" } else { "pressing" };
        assert!(
            due.map_or(ran <= most, |due| ran == due),
            "{what} {key:?} on {now:?} sent {ran} commands, not {due:?} or at most {most}"
        );
        focus(window, &format!("{what} {key:?} on {now:?}"));
        sent += ran;
    }
    window.key(key, Modifiers::NONE, false);
    window.frame();
    sent
}

/// A letter that means a command isn't typed as well, also where the command takes the focus to a field, and however
/// long its key is held.
fn letters_that_are_commands_type_nothing<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    let letters = |window: &D| -> Vec<char> {
        let page = window.app().page();
        page.shortcuts.iter().map(|it| it.character).collect()
    };
    let mut window = start::<D, A>(open);
    for letter in letters(&window) {
        let stops = window.app().page().stops();
        for _ in 0..stops {
            let app = window.app();
            let control = app.focus.as_ref().and_then(|id| app.page().find(id));
            let is_in_field = control.is_some_and(|control| control.kind.takes_text());
            if !is_in_field {
                break;
            }
            window.tab(true);
            settle(&mut window);
        }
        held_with_another_key_a_letter_is_no_command(&mut window, letter);
        let before = window.app().ran;
        for _ in 0..3 {
            window.key(Key::Char(letter), Modifiers::NONE, true);
            settle(&mut window);
        }
        window.key(Key::Char(letter), Modifiers::NONE, false);
        let app = window.app();
        let (ran, edits) = (app.ran - before, app.edits);
        assert!(
            (ran, edits) == (1, 0),
            "keys: {letter:?} sent {ran} commands, and was typed {edits} times"
        );
        window = start::<D, A>(open);
    }
}

/// A letter that means a command means none with Control, Alt, or Meta held, and types nothing.
fn held_with_another_key_a_letter_is_no_command<D: Driver<A>, A: App<Id: Debug>>(
    window: &mut D,
    letter: char,
) {
    let (control, alt, meta) = (true, true, true);
    let none = Modifiers::NONE;
    for modifiers in [
        Modifiers { control, ..none },
        Modifiers { alt, ..none },
        Modifiers { meta, ..none },
    ] {
        let key = Key::Char(letter);
        let press = Press {
            modifiers,
            ..key.into()
        };
        if window.app().page().around().any(|known| *known == press) {
            continue;
        }
        let app = window.app();
        let before = (app.ran, app.edits);
        window.press(key, modifiers);
        settle(window);
        let app = window.app();
        assert!(
            (app.ran, app.edits) == before,
            "keys: {letter:?} did something with {modifiers:?} held"
        );
    }
}

/// A field says what is typed into it by a command, sends nothing else for the Enter that accepts composed
/// text, and sends once for an Enter that comes with letters before it, or not at all where it only has lines. One that is
/// refused keeps what it said. See [`keep_backend`] for what it sends.
fn fields_take_text<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    let first = start::<D, A>(open);
    let mut fields = stops(&first);
    fields.retain(|id| {
        let control = first.app().page().find(id);
        control.is_some_and(|control| control.kind.takes_text())
    });
    for id in &fields {
        let mut window = start_at::<D, A>(open, id);
        let control = window.app().page().find(id);
        let is_held = control.is_some_and(|it| it.refused.is_some());
        let meta = Modifiers {
            meta: true,
            ..Modifiers::NONE
        };
        window.press(Key::Char('j'), meta);
        settle(&mut window);
        assert_eq!(
            window.app().edits,
            0,
            "text: a letter with Meta held is typed in {id:?}"
        );
        for (text, is_composed) in [("typed", false), ("composed", true)] {
            if is_composed {
                window.compose(text);
            } else {
                window.text(text);
            }
            let before = window.app().edits;
            settle(&mut window);
            assert!(
                window.app().edits > before,
                "text: {text:?} in {id:?} is no command"
            );
            assert!(
                window.app().ran == 0,
                "text: {text:?} in {id:?} sent something"
            );
            window.told(|heard| {
                let said = heard
                    .nodes
                    .get(&node_id(id))
                    .and_then(|node| node.value.as_deref());
                let is_there = said.is_some_and(|said| said.contains(text));
                assert!(
                    is_there != is_held,
                    "accessibility: {text:?} is typed in {id:?}, held: {is_held}, and a tool is told {said:?}"
                );
            });
        }
        // What is empty may refuse to be sent, and isn't now. An Enter in lines begins one, and sends nothing.
        let control = window.app().page().find(id);
        let sends = |it: &Control<_>| it.refused.is_none() && !matches!(it.kind, Kind::Lines);
        let due = usize::from(control.is_some_and(|control| sends(&control)));
        window.text("more");
        window.key(Key::Enter, Modifiers::NONE, true);
        settle(&mut window);
        let ran = window.app().ran;
        assert!(ran == due, "text: Enter in {id:?} sent {ran}, not {due}");
        focus(&window, "Enter");
    }
}

/// After how many frames a press is no longer the second of a double click.
const DOUBLE: usize = 30;

/// A click, and a finger's tap, send what the control on top declares, once, and wherever they land, the focus is
/// somewhere.
fn click_sends_once<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> usize {
    let mut window = start::<D, A>(open);
    let hit = |window: &D, at: Point| {
        let mut drawn = window.app().drawn.iter().rev();
        drawn.find(|it| it.shown.contains(at)).cloned()
    };
    let shown = window.app().drawn.iter().map(|it| it.shown);
    let shown = shown.filter(|shown| shown.width() > 1.0 && shown.height() > 1.0);
    let places = shown.map(|shown| shown.center());
    let places = places.filter_map(|at| Some((at, hit(&window, at)?)));
    let mut places: Vec<(Point, Seen<A::Id>)> = places.collect();
    // The middle of a region may lie on a control in it, and two clicks on it so near each other would be a double one.
    let mut met: Vec<(Point, Seen<A::Id>)> = Vec::new();
    places.retain(|(at, hit)| {
        let is_near = |(other, seen): &(Point, Seen<A::Id>)| {
            seen.id == hit.id && (other.x - at.x).hypot(other.y - at.y) < 16.0
        };
        let is_new = !met.iter().any(is_near);
        met.push((*at, hit.clone()));
        is_new
    });
    let mut sent = 0;
    let both = places
        .into_iter()
        .flat_map(|it| [(it.clone(), false), (it, true)]);
    for ((at, first), is_finger) in both {
        // The same window goes on until a click has put something else there.
        let is_it = |now: Seen<A::Id>| now.id == first.id && now.part == first.part;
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
        let is_usable = control.refused.is_none();
        let due = match hit.part {
            Part::Key(key) => own::<A>(&page, &hit.id, &key.into()),
            Part::Whole => (control.kind.click()).map(|_| usize::from(is_usable)),
            Part::Option(_) => Some(usize::from(is_usable)),
            Part::List => Some(0),
        };
        // What the click made anew, as a view that opens, has the focus no more.
        let generations = page.keys_of(&hit.id);
        drop(page);
        let takes_focus = control.takes_focus();
        if control.is_stop {
            // The click before may have started what this one stops, and a double click leaves that going.
            for _ in 0..DOUBLE {
                window.frame();
            }
        }
        let app = window.app();
        let before = (app.ran, app.wants, focus(&window, "it opened"));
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
        let ran = window.app().ran - before.0;
        let what = if is_finger { "tap" } else { "click" };
        assert!(
            due.map_or(ran <= 1, |due| ran == due),
            "a {what} on {:?} sent {ran} commands, not {due:?}",
            hit.id
        );
        let now = focus(&window, &format!("a click on {:?}", hit.id));
        let app = window.app();
        let page = app.page();
        let is_moved =
            app.wants != before.1 || page.place(&hit.id).is_none() || !page.has_keys(&generations);
        drop(page);
        let due = if takes_focus { &hit.id } else { &before.2 };
        assert!(
            is_moved || now == *due,
            "focus: a {what} on {:?} left it on {now:?}",
            hit.id
        );
        assert!(
            is_moved || !app.is_marked,
            "focus: a {what} on {:?} marks {now:?}, as a key would",
            hit.id
        );
        sent += ran;
    }
    for part in 0..24_u8 {
        let (column, row) = (f32::from(part % 4), f32::from(part / 4));
        let at = Point::new(
            open.width * (column + 0.5) / 4.0,
            HEIGHT * (row + 0.5) / 6.0,
        );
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

/// An accessibility tool is told of every control that nothing covers, drawn or not, by a name, in the tree.
fn everything_is_told<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> Told {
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
    // Also what was there as the window opened.
    let live = controls(&page).into_iter().filter(|(id, control)| {
        control.node().role.live().is_some() && !control.name.is_empty() && !page.covers(id)
    });
    for (id, Control { name, .. }) in live {
        let is_announced = window.told(|heard| heard.announced().contains(&name));
        assert!(
            is_announced,
            "accessibility: {id:?} is live, and {name:?} wasn't announced"
        );
    }
    let ids = controls(&page).into_iter().map(|(id, _)| id);
    let drawn: HashSet<NodeId> = app.drawn.iter().map(|it| node_id(&it.id)).collect();
    let stops: Vec<NodeId> = ids.map(|id| node_id(&id)).collect();
    let undrawn = stops.iter().filter(|id| !drawn.contains(id)).count();
    Told {
        controls: stops.len(),
        undrawn,
        lists: 0,
    }
}

/// Every control that does something.
fn controls<I: Clone + PartialEq + Hash, C: Clone>(page: &Page<'_, I, C>) -> Vec<(I, Control<C>)> {
    let mut all = Vec::new();
    for entry in page.entries() {
        match entry {
            Entry::Open(id, control) | Entry::One(id, control) => {
                all.push((id.clone(), control.clone()))
            }
            Entry::List(_, many) => all.extend(each(many)),
            Entry::Close => {}
        }
    }
    all.retain(|(_, control)| control.stop != Stop::Never || !matches!(control.kind, Kind::Inert));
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
    let page = app.page();
    for (id, control) in controls(&page) {
        // What a modal dialog covers is hidden from a tool, or not drawn at all, as on a phone.
        if page.covers(&id) {
            continue;
        }
        let node = heard.nodes.get(&node_id(&id));
        let Some(node) = node.filter(|_| reached.contains(&node_id(&id))) else {
            return Some(format!("{id:?} isn't told of"));
        };
        if control.name.is_empty() || node.label.as_deref() != Some(control.name.as_str()) {
            return Some(format!("{id:?} is called {:?}", node.label));
        }
    }
    None
}

/// At every width, each control is where its picture is, nothing is cut off at the side, every text can be told from
/// what is behind it, and the focus stays.
fn everything_fits<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>, worn: Look) {
    let mut window = D::open((WIDTHS[5], HEIGHT), Watched::new((open.app)(worn)));
    settle(&mut window);
    let mut before = focus(&window, "it opened");
    for width in WIDTHS {
        let wants = window.app().wants;
        window.resize((width, HEIGHT));
        settle(&mut window);
        fits(&window, width, &format!("{worn:?} at {width}"));
        // Where there is less room it may be gone, or under what opens then, which the program knows.
        let now = focus(&window, "a new width");
        let is_there = window.app().page().place(&before).is_some();
        assert!(
            now == before || !is_there || window.app().wants > wants,
            "{worn:?} at {width}: the focus moved"
        );
        before = now;
    }
}

/// What is drawn in a window this wide, `when` it is: each control where its picture is, nothing cut off at the side, and
/// every text to be told from what is behind it.
fn fits<A: App<Id: Debug>>(window: &impl Driver<A>, width: f32, when: &str) {
    look(window, when);
    let app = window.app();
    if let Some((one, other)) = screen::crossed(app.marks()) {
        panic!("{when}: {one:?} and {other:?} are painted over each other");
    }
    let page = app.page();
    for it in &app.drawn {
        assert!(
            page.find(&it.id).is_some(),
            "{when}: {:?} is placed, and isn't declared",
            it.id
        );
        let is_inside = it.rect.left >= -1.0 && it.rect.right <= width + 1.0;
        assert!(is_inside, "{when}: {:?} is at {:?}", it.id, it.rect);
    }
    let refused = app.drawn.iter().filter(|it| {
        let control = page.find(&it.id);
        // What a person wrote in a field is theirs to read, whether or not they can change it now.
        control.is_some_and(|it| it.refused.is_some() && !it.kind.takes_text())
    });
    let refused: Vec<Rect> = refused.map(|it| it.rect).collect();
    drop(page);
    if let Some(fault) = screen::apart(app) {
        panic!("{when}: {fault}");
    }
    let texts = app.marks.iter().filter_map(|mark| match mark {
        Mark::Text(text) => Some(text),
        _ => None,
    });
    let texts: Vec<&Painted> = texts.collect();
    assert!(!texts.is_empty(), "{when}: no text shows");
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
            "{when}: {text:?} at {rect:?} is cut off by {clip:?}"
        );
        let is_refused = refused.iter().any(|it| it.cut(rect) == *rect);
        let least = if is_refused { REFUSED } else { CONTRAST };
        for (ink, behind) in inks {
            let found = contrast(*ink, *behind);
            assert!(
                found >= least,
                "{when}: {text:?} has a contrast of {found:.1}, {ink:?} on {behind:?}"
            );
        }
    }
}

/// Finds each of [`Watched::marks`] in [`Driver::screen`], by its place there.
///
/// # Panics
///
/// If one didn't come out, or not in its turn, or otherwise than it was asked for.
pub fn look<A: App>(window: &impl Driver<A>, when: &str) -> Vec<usize> {
    let app = window.app();
    let places = screen::placed(app.marks(), &window.screen(), &app.window);
    let places = places.unwrap_or_else(|fault| panic!("screen: {when}, {fault}"));
    let (asked, shape) = (app.shape, window.shape());
    assert!(
        asked.is_none() || shape == asked,
        "screen: {when}, the pointer is {shape:?}, not {asked:?}"
    );
    places
}

/// Three of a wheel's lines down the page.
const LINES: Wheel = Wheel {
    lines: -3.0,
    points: 0.0,
};

/// Something a person does in a window.
type Step<D> = fn(&mut D);

/// A window that asks for no more frames looks and reads as it would after some more. One that forgot to ask would
/// stand still half way.
fn rest_is_rest<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    // From its first frame, since what is done little by little may forget to ask where it ends.
    let app = Watched::new((open.app)(Look::default()));
    let mut window = D::open((open.width, HEIGHT), app);
    let steps: [(&str, Step<D>); 10] = [
        ("it opened", |_| {}),
        ("a new width", |window| window.resize((500.0, HEIGHT))),
        ("another", |window| window.resize((760.0, HEIGHT))),
        ("Tab", |window| window.tab(false)),
        ("Home", |window| window.press(Key::Home, Modifiers::NONE)),
        ("the wheel", |window| {
            window.point(Point::new(200.0, HEIGHT / 2.0));
            window.wheel(LINES);
        }),
        ("End", |window| window.press(Key::End, Modifiers::NONE)),
        ("the wheel", |window| window.wheel(LINES)),
        ("two fingers", |window| {
            // All of it in one frame, so that another row is under the pointer.
            let (lines, points) = (0.0, 70.0);
            window.wheel(Wheel { lines, points });
        }),
        ("the pointer left", |window| {
            window.point(Point::new(1.0, 1.0));
        }),
    ];
    for (what, step) in steps {
        step(&mut window);
        window.frame();
        window.rest();
        look(&window, what);
        let told = |window: &D| window.told(|heard| (heard.nodes.clone(), heard.focus));
        let before = (window.screen(), told(&window));
        for _ in 0..4 {
            window.frame();
        }
        let after = (window.screen(), told(&window));
        assert!(
            before.0 == after.0,
            "rest: after {what}, it looked otherwise later"
        );
        assert!(
            before.1 == after.1,
            "rest: after {what}, a tool was told more later"
        );
    }
}

/// A key shows where the focus is, also after a click took it there.
fn a_key_marks_the_focus<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    let mut window = start::<D, A>(open);
    let app = window.app();
    let mut places: Vec<(Point, A::Id)> = Vec::new();
    for it in &app.drawn {
        let takes_focus = (app.page().find(&it.id)).is_some_and(|control| control.takes_focus());
        let is_seen = it.shown.width() > 1.0 && it.shown.height() > 1.0;
        if takes_focus && is_seen && places.iter().all(|(_, id)| *id != it.id) {
            places.push((it.shown.center(), it.id.clone()));
        }
    }
    for (at, id) in places.into_iter().take(8) {
        window.click(at);
        window.press(Key::Left, Modifiers::NONE);
        let now = focus(&window, "a click and a key");
        let control = window.app().page().find(&now);
        let is_text = control.is_some_and(|control| control.kind.takes_text());
        assert!(
            is_text || window.app().is_marked,
            "focus: a click on {id:?} and a key left it on {now:?}, which isn't marked"
        );
    }
}

/// Frames take their time and no more while keys are held on each control, and while the width changes.
fn frames_are_quick<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> Pace {
    let mut window = start::<D, A>(open);
    // Timed as a person's window has them: what can wait is counted in time, so each frame does only what fits.
    window.set_budget(Budget::default());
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
        window.resize((open.width + f32::from(step) * 4.0, HEIGHT));
        window.frame();
        took.push(window.app().took);
    }
    took.sort();
    let at = |part: usize| took[(took.len() - 1) * part / 100];
    let (median, most) = (at(50), at(95));
    let limit = time_limit(FRAME);
    assert!(
        most <= limit,
        "time: one frame in twenty takes over {most:?}, not {limit:?}"
    );
    Pace { median, most }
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
    part: Part,
    drags: bool,
}

/// Something that was painted.
pub enum Mark {
    /// A filled box, as much as shows of it.
    Fill(Rect, Color),
    /// A box's edge, how wide it is, its color, and what was shown of the window then.
    Edge(Rect, f32, Color, Rect),
    /// A text.
    Text(Painted),
    /// A vector path, how it was painted, and what was shown of the window then.
    Path(Path, Paint, Rect),
    /// A picture: the box it fills, and what was shown of the window then.
    Picture(Rect, Rect),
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
    /// How each part of it was to look.
    styles: Vec<(Range<usize>, Style)>,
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
    /// How many commands it ran, but for those that say what is in a field.
    ran: usize,
    /// Those commands.
    sent: Vec<A::Command>,
    /// How many said what is in a field, and how many are about to.
    edits: usize,
    due: usize,
    /// Where the focus is to go, as if the program wanted it.
    goes: Option<A::Id>,
    /// How often the program itself sent the focus somewhere.
    wants: usize,
    focus: Option<A::Id>,
    is_marked: bool,
    /// The active option of the select whose list is open.
    active: Option<(A::Id, usize)>,
    /// The lists whose regions the toolkit makes stops, which a rule asks the page for.
    unreached: Vec<&'static str>,
    /// The lists that had more than they showed in the last frame, and so a scroll bar.
    scrolled: Vec<&'static str>,
    drawn: Vec<Seen<A::Id>>,
    marks: Vec<Mark>,
    /// The window, when they were painted.
    window: Rect,
    shape: Option<Shape>,
    started: Instant,
    took: Duration,
}

impl<A: App> Watched<A> {
    /// Puts eyes on one.
    pub fn new(app: A) -> Self {
        Self {
            app,
            ran: 0,
            sent: Vec::new(),
            edits: 0,
            due: 0,
            goes: None,
            wants: 0,
            focus: None,
            is_marked: false,
            active: None,
            unreached: Vec::new(),
            scrolled: Vec::new(),
            drawn: Vec::new(),
            marks: Vec::new(),
            window: Rect::sized(Point::ZERO, 0.0, 0.0),
            shape: None,
            started: Instant::now(),
            took: Duration::ZERO,
        }
    }

    /// How long the last frame took.
    pub fn took(&self) -> Duration {
        self.took
    }

    /// Where the focus is.
    pub fn focus(&self) -> Option<&A::Id> {
        self.focus.as_ref()
    }

    /// Where each control was drawn, as much as shows of it, with the key a click there stands for: where to click it. It
    /// never reaches past what shows, however far the control does, so whether one is in view is for [`whole`](Self::whole).
    pub fn places(&self) -> impl Iterator<Item = (&A::Id, Rect, Option<Key>)> {
        self.drawn.iter().map(|it| {
            let key = match it.part {
                Part::Key(key) => Some(key),
                _ => None,
            };
            (&it.id, it.shown, key)
        })
    }

    /// Where a control is, with what of it is out of view.
    pub fn extent(&self, id: &A::Id) -> Option<Rect> {
        let whole = self.wholes(id).map(|it| it.rect);
        whole.reduce(|all, it| all.join(it))
    }

    /// Where a control is, if all of it shows in the window and in every part that scrolls and holds it. What is drawn over
    /// it later isn't looked at.
    pub fn whole(&self, id: &A::Id) -> Option<Rect> {
        /// How much may be cut from a side, in points: what an edge between two pixels loses.
        const LEAST: f32 = 0.5;
        let is_whole = self.wholes(id).all(|it| {
            let (is, shows) = (it.rect, it.shown);
            shows.left - is.left <= LEAST
                && shows.top - is.top <= LEAST
                && is.right - shows.right <= LEAST
                && is.bottom - shows.bottom <= LEAST
        });
        self.extent(id).filter(|_| is_whole)
    }

    /// What was drawn of a control as a whole: more than once where it stands in several pieces.
    fn wholes(&self, id: &A::Id) -> impl Iterator<Item = &Seen<A::Id>> {
        let own = self.drawn.iter().filter(move |it| it.id == *id);
        own.filter(|it| it.part == Part::Whole)
    }

    /// What the last frame painted, in order, without what is in fields.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The pointer's shape that was asked for in the last frame.
    pub fn shape(&self) -> Option<Shape> {
        self.shape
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
        let mut page = self.app.page();
        page.stop_at(&self.unreached);
        page
    }

    fn run(&mut self, command: A::Command, backend: &mut dyn Backend) {
        if self.due > 0 {
            // What is in the fields comes first after everything was shown.
            (self.due, self.edits) = (self.due - 1, self.edits + 1);
        } else {
            self.ran += 1;
            self.sent.push(command.clone());
        }
        self.app.run(command, backend);
    }

    fn show(&mut self, ui: &mut Ui<'_, A::Id>) {
        let window = ui.window();
        let (backend, mut given) = ui.split();
        let mut eyes = Eyes::new(backend, window);
        let mut own = Ui::new(given.again(), &mut eyes);
        self.app.show(&mut own);
        // Over all of it, as the toolkit does for a program with no eyes on it.
        own.show_over();
        self.marks = eyes.marks;
        self.window = window;
        self.shape = eyes.shape;
        self.took = self.started.elapsed();
        let view = View::of(&given);
        self.due = view.edits;
        self.focus = view.focus.cloned();
        self.is_marked = view.is_marked;
        self.active = view.active.map(|(id, active)| (id.clone(), active));
        self.unreached = view.unreached.to_vec();
        self.scrolled = view.scrolled;
        let place = |it: &&Drawn<A::Id>| Seen {
            id: it.id.clone(),
            rect: it.rect,
            shown: it.shown,
            part: it.part,
            drags: it.drags,
        };
        self.drawn = view.drawn.iter().map(place).collect();
    }

    fn landed(&mut self, command: A::Command, backend: &mut dyn Backend) {
        // No person asked for it, so it's none of what a press or a click sent.
        self.app.landed(command, backend);
    }

    fn events(&mut self) -> Vec<Effect<A::Id>> {
        let mut events = self.app.events();
        self.wants += events.len();
        events.extend(self.goes.take().map(Effect::Focus));
        events
    }
}

/// Hands everything on to a backend, and remembers what was asked for.
struct Eyes<'a> {
    backend: &'a mut dyn Backend,
    clip: Rect,
    marks: Vec<Mark>,
    shape: Option<Shape>,
}

impl<'a> Eyes<'a> {
    fn new(backend: &'a mut dyn Backend, clip: Rect) -> Self {
        Self {
            backend,
            clip,
            marks: Vec::new(),
            shape: None,
        }
    }
}

/// The color at a place, with all that was filled there by these.
fn behind(marks: &[Mark], at: Point) -> Option<Color> {
    let fills = marks.iter().filter_map(|mark| match mark {
        Mark::Fill(rect, color) if rect.contains(at) => Some(*color),
        _ => None,
    });
    fills.reduce(|behind, color| over(color, behind))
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
        self.marks.push(Mark::Edge(rect, width, color, self.clip));
        self.backend.edge(rect, round, width, color);
    }
    fn path(&mut self, path: &Path, paint: Paint) {
        self.marks.push(Mark::Path(path.clone(), paint, self.clip));
        self.backend.path(path, paint);
    }
    fn picture(&mut self, rect: Rect, picture: &Picture) {
        self.marks.push(Mark::Picture(rect, self.clip));
        self.backend.picture(rect, picture);
    }
    fn text(&mut self, at: Point, laid: &Laid, color: Option<Color>) {
        let rect = Rect::sized(at, laid.width, laid.height);
        let first = Point::new(at.x + 1.0, at.y + laid.height.min(16.0) / 2.0);
        let behind = behind(&self.marks, first);
        let styles = laid.job.styles.iter();
        let inks = styles.map(|(_, style)| color.unwrap_or(style.color));
        self.marks.push(Mark::Text(Painted {
            text: laid.job.text.clone(),
            rect,
            clip: self.clip,
            lines: laid.lines().to_vec(),
            color,
            styles: laid.job.styles.clone(),
            inks: behind.map_or(Vec::new(), |behind| {
                inks.map(|ink| (over(ink, behind), behind)).collect()
            }),
        }));
        self.backend.text(at, laid, color);
    }
    fn edit(&mut self, node: NodeId, field: Field<'_>, doing: Doing<'_>) -> Edited {
        self.backend.edit(node, field, doing)
    }
    fn point(&mut self, shape: Shape) {
        self.shape = Some(shape);
        self.backend.point(shape);
    }
    fn copy(&mut self, text: String) {
        self.backend.copy(text);
    }
    fn visit(&mut self, page: &WebAddress) {
        self.backend.visit(page);
    }
    fn pick(&mut self, title: Option<&str>) {
        self.backend.pick(title);
    }
    fn is_picking(&self) -> bool {
        self.backend.is_picking()
    }
    fn wake_after(&mut self, time: Duration) {
        self.backend.wake_after(time);
    }
    fn close(&mut self) {
        self.backend.close();
    }
    fn update(&mut self, update: Update) {
        self.backend.update(update);
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, is_shared, limit_on};

    /// On a person's machine the gate stands as it is.
    #[test]
    fn a_shared_runner_alone_has_twice_the_time() {
        let gate = Duration::from_millis(4);
        assert_eq!(limit_on(false, gate), gate);
        assert_eq!(limit_on(true, gate), Duration::from_millis(8));
        for (ci, is_one) in [
            (None, false),
            (Some(""), false),
            (Some("false"), false),
            (Some("0"), false),
            (Some("true"), true),
            (Some("1"), true),
        ] {
            assert_eq!(is_shared(ci), is_one, "{ci:?}");
        }
    }
}
