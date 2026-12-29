//! What every component promises, whatever the backend: the rules, written once, for tests to run.
//!
//! Each opens a program again and again, uses it as a person would, and panics at the first rule that is broken. A
//! backend takes part by being a [`Driver`]. The rules are of four kinds, by what can break them:
//!
//! - [`keep_page`]: what the page and the toolkit decide, whatever draws it: that no two things have one name, Tab's order,
//!   what a key or a click sends, what is covered, and that all of what an act brings comes by itself. A
//!   screen keeps these once for each state of it, on one backend.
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
mod rest;
mod screen;
mod select;
mod stands;

pub use form::{Act, Form, keep_backend};
pub use native_surface::adapter::Heard;
pub use screen::{Area, Ink, Letters, Out};

use native_frame::{App, Effect, Memory};
use native_interaction::{Drawn, Part};
use native_interface::aria::{Action, NodeId, ROOT};
use native_interface::{
    Control, Entry, Key, Kind, Many, Modifiers, Place, Press, Stop, focus_node, node_id, option_id,
    route,
};
use native_surface::adapter::Update;
use native_surface::{
    Backend, Color, Dialog, Doing, Edited, Event, Field, FileList, Files, Input, Job, Laid, Line,
    NoFiles, Paint, Path, Picture, Point, Rect, Shape, Style, WebAddress, Wheel,
};
use native_view::{Budget, Page, Pressing, Ui};
use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What a finger does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// It comes down here.
    Down(Point),
    /// It goes here.
    Moved(Point),
    /// It goes up here.
    Up(Point),
}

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
    /// Has so much time go by without a frame: the next one comes that much later.
    fn idle(&mut self, time: Duration);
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
    /// A finger touches a place, or leaves it. Where it goes, [`point`](Self::point) says too, while it is the only one.
    fn finger(&mut self, at: Point, is_down: bool) {
        let touch = if is_down { Touch::Down } else { Touch::Up };
        self.touch(0, touch(at));
    }
    /// One of several fingers does something, each by its number.
    fn touch(&mut self, finger: u64, touch: Touch);
    /// The wheel turns, or two fingers move on a touchpad.
    fn wheel(&mut self, by: Wheel) {
        self.wheel_with(by, Modifiers::NONE);
    }
    /// The wheel turns while keys are held.
    fn wheel_with(&mut self, by: Wheel, held: Modifiers);
    /// An accessibility tool asks for something to be done with a node.
    fn ask(&mut self, action: Action, node: NodeId);
    /// It asks for a value of a node, as of a slider.
    fn ask_value(&mut self, node: NodeId, value: f64);
    /// Backspace is pressed, or Delete, or either with the key that means a whole word.
    fn erase(&mut self, back: bool, word: bool);
    /// The program.
    fn app(&self) -> &Watched<A>;
    /// What the window keeps of the person in it.
    fn memory(&self) -> &Memory<A::Id>;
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
    /// The dialogs that were opened since this was asked last, and `None` for each that was
    /// closed by the program. No dialog opens.
    fn picks(&mut self) -> Vec<Option<Dialog>>;
    /// Whether the window was told to close.
    fn is_closed(&self) -> bool;
    /// Counts what each frame has for work that can wait by `budget`, from the next frame on. A driver opens with
    /// [`budget`], in steps.
    fn set_budget(&mut self, budget: Budget);
    /// Whether two texts are one that was laid out once and kept.
    fn is_kept(one: &Laid, other: &Laid) -> bool;

    /// The controls there are now, as a person uses them after the last frame: the [`Memory`] knows which regions are stops.
    fn used<'a>(&'a self) -> native_view::Used<'a, A::Id, A::Command>
    where
        A: 'a,
    {
        self.memory().used(self.app().page())
    }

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
    /// Shows what was done since the last frame, and has so much time pass as it does for a person who waits: the window shows each
    /// frame that it asked for, when it asked for it, and none besides. So what has to come by itself, such as a button that takes
    /// a press after a while, comes only if the window asks for the frame that it comes in.
    fn pass(&mut self, time: Duration) {
        self.frame();
        let mut left = time;
        while let Some(next) = self.wakes().map(|it| it.max(FRAME_TIME)) {
            if next > left {
                break;
            }
            self.idle(next - FRAME_TIME);
            self.frame();
            left -= next;
        }
        self.idle(left);
    }
    /// Waits until what shows has stood for so long that a press is for it, where that
    /// [can't be taken back](native_interface::Control::is_final).
    fn stand(&mut self) {
        self.pass(FRAME_TIME * STOOD);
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
/// How long after the one before a frame comes in a [`Driver`]'s window, where nothing [idles](Driver::idle).
pub const FRAME_TIME: Duration = Duration::from_millis(16);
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
    /// How many presses of a letter that stands for an arrow were compared with that arrow, and came to the same.
    pub steered: usize,
    /// How many acts were looked at again after three frames that nobody asked for, and showed no more.
    pub rested: usize,
    /// How many controls whose press can't be taken back were followed until the window told them as ready for one.
    pub stood: usize,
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
    the_first_key_shows_where_the_focus_is::<D, A>(&open);
    tab_goes_round::<D, A>(&open);
    used.stood = stands::what_cant_be_taken_back_is_told_as_ready::<D, A>(&open).len();
    used.sent += keys_send_once::<D, A>(&open);
    fields_take_text::<D, A>(&open);
    used.sent += click_sends_once::<D, A>(&open);
    used.alike = covered::a_click_is_its_key::<D, A>(&open);
    letters_that_are_commands_type_nothing::<D, A>(&open);
    used.steered = a_letter_is_its_arrow::<D, A>(&open);
    covered::nothing_reaches_what_is_covered::<D, A>(&open);
    covered::a_lost_release_ends_it::<D, A>(&open);
    used.alike += select::a_list_takes_what_is_done_on_it::<D, A>(&open);
    used.rested = rest::all_of_it_comes::<D, A>(&open, |_| true);
    used
}

/// Keeps the one rule that all that comes of an act shows by itself, at the stops that `is_tried` says, where all of
/// [`keep_page`] would cost too much. Returns how many acts it followed.
///
/// # Panics
///
/// Where something shows only by a frame that nothing asked for.
pub fn keep_rest<D, A>(
    width: f32,
    open: impl Fn(Look) -> A,
    is_tried: impl Fn(&A::Id) -> bool,
) -> usize
where
    D: Driver<A>,
    A: App<Id: Debug>,
{
    rest::all_of_it_comes::<D, A>(&Open { app: &open, width }, is_tried)
}

/// Keeps the one rule that what [can't be taken back](native_interface::Control::is_final) is told as ready for a press once it has
/// stood for half a second, frame by frame, in a window this wide, which is then made so high that all of the page shows. Returns those that it
/// followed, so that a test can say which there have to be, each with whether it was out of view until then.
///
/// # Panics
///
/// Where one is told as ready a frame too early or too late, or is never in view, or something else moves meanwhile.
pub fn keep_stands<D, A>(width: f32, open: impl Fn(Look) -> A) -> Vec<(A::Id, bool)>
where
    D: Driver<A>,
    A: App<Id: Debug>,
{
    stands::what_cant_be_taken_back_is_told_as_ready::<D, A>(&Open { app: &open, width })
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
/// ([`overlaps`], which says what it can't see). A tool is told where each thing stands. Returns how many stops it looked at.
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
    stand(&mut window);
    window
}

/// Has what shows stand, where a press there could be for nothing else.
fn stand<A: App>(window: &mut impl Driver<A>) {
    let page = window.used();
    let has_final = page.entries().any(|(entry, _)| match entry {
        Entry::Open(_, it) | Entry::One(_, it) => it.is_final,
        _ => false,
    });
    drop(page);
    if has_final {
        window.stand();
    }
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

/// What shows after a command is as it would be laid out anew. A list whose rows say other words now, and whose
/// [version](Many::version) stayed, goes on with the old ones.
fn shows_as_anew<A: App<Id: Debug>>(window: &mut impl Driver<A>, after: &str) {
    let texts = |window: &mut _| -> Vec<(String, Rect)> {
        let marks = Driver::app(window).marks.iter();
        let texts = marks.filter_map(|mark| match mark {
            Mark::Text(it) => Some((it.text.clone(), it.rect)),
            _ => None,
        });
        texts.collect()
    };
    let before = texts(window);
    window.app_mut().anew += 1;
    window.frame();
    let now = texts(window);
    // Rows out of view are measured again, which may move the end of a long list by a part of a pixel.
    let is_near = |one: &Rect, other: &Rect| {
        (one.left - other.left).abs() < 1.0 && (one.top - other.top).abs() < 1.0
    };
    let mut both = before.iter().zip(&now);
    let differs = both.find(|(one, other)| one.0 != other.0 || !is_near(&one.1, &other.1));
    assert!(
        differs.is_none() && before.len() == now.len(),
        "after {after} it shows {:?}, and laid out anew {:?}",
        differs.map(|it| it.0),
        differs.map(|it| it.1)
    );
}

/// Where the focus is, which must be somewhere: on a control there is, and a tool has been told so. Or that it is on the window,
/// where nobody has met it on that control yet, and nowhere else. When that may be so [each frame](Watched::meets) is held to.
fn focus<A: App<Id: Debug>>(window: &impl Driver<A>, after: &str) -> A::Id {
    let app = window.app();
    let Some(focus) = &app.focus else {
        panic!("focus: nowhere after {after}");
    };
    let is_there = window.used().place(focus).is_some();
    assert!(
        is_there,
        "focus: on {focus:?}, which can't have it, after {after}"
    );
    let told = window.told(|heard| heard.focus);
    let control = window.used().find(focus);
    let due = match &app.active {
        // It is met as it is marked.
        _ if app.is_put && !app.is_marked => ROOT,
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
    for (entry, _) in page.entries() {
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

/// Holds a page to one thing by each name, the regions, the parts of texts and the rows of lists among them, or panics.
/// All that asks by a name has the first by it, so of the second a person would see the first one's words, and a tool
/// hear nothing.
///
/// # Panics
///
/// Where a page declares two by one name.
pub fn names_are_one<I: Clone + PartialEq + Hash + Debug, C: Clone>(page: &Page<'_, I, C>) {
    let mut names = HashSet::new();
    let mut hold = |id: &I| {
        assert!(names.insert(node_id(id)), "names: {id:?} stands twice");
    };
    for (entry, _) in page.entries() {
        match entry {
            Entry::Open(id, _) | Entry::One(id, _) | Entry::Part(id, _) => hold(id),
            Entry::List(_, many) => (0..many.count()).for_each(|index| hold(&many.id(index))),
            Entry::Close | Entry::Scrolls(_) => {}
        }
    }
}

/// Holds that no row that shows stops something. A press on what has just come to stop something is for nothing at first, and
/// the toolkit sees that of no row.
fn rows_stop_nothing<A: App>(page: &Page<'_, A::Id, A::Command>, drawn: &[Seen<A::Id>]) {
    for (entry, _) in page.entries() {
        let Entry::List(name, many) = entry else {
            continue;
        };
        let mut rows = drawn.iter().filter_map(|it| many.index(&it.id));
        if let Some(row) = rows.find(|row| many.control(*row).is_stop) {
            panic!(
                "stops: row {row} of the list {name:?} stops something, and a second press on it isn't held"
            );
        }
    }
}

/// Holds that nothing but a button or a link says that it starts something, or panics. The second press of a double click on what
/// does is for nothing, and one on a check box turns it back.
fn only_buttons_start<A: App>(page: &Page<'_, A::Id, A::Command>, drawn: &[Seen<A::Id>]) {
    let shown = drawn.iter().filter_map(|it| page.find(&it.id));
    for control in shown.filter(|it| it.starts) {
        let is_button = matches!(control.kind, Kind::Button(_) | Kind::Link(_));
        assert!(
            is_button,
            "starts: {:?} is no button, and the second of two quick clicks on it is lost",
            control.name
        );
    }
}

/// Where a window opens with the focus where no person, program or dialog put it, nothing shows that. So the first Tab marks that
/// very control, as a browser's goes to the first, and Enter or Space marks it and sends nothing. A tool hears so as it is marked,
/// and until then that the focus is on the window.
fn the_first_key_shows_where_the_focus_is<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    for key in [None, Some(Key::Enter), Some(Key::Space)] {
        let mut window = start::<D, A>(open);
        if window.app().wants > 0 || !window.used().layers().is_empty() {
            return;
        }
        let first = focus(&window, "it opened");
        let acts =
            |key: Key| own::<A>(&window.used(), &first, &key.into()).is_some_and(|it| it > 0);
        if key.is_some_and(|key| !acts(key)) {
            continue;
        }
        assert!(!window.app().is_marked, "it opened with {first:?} marked");
        let told = window.told(|heard| heard.focus);
        assert_eq!(told, Some(ROOT), "a tool is told that nobody has met yet");
        match key {
            Some(key) => window.press(key, Modifiers::NONE),
            None => window.tab(false),
        }
        settle(&mut window);
        let app = window.app();
        let what = key.map_or("Tab".to_owned(), |key| format!("{key:?}"));
        assert!(
            app.focus.as_ref() == Some(&first) && app.is_marked && app.ran == 0,
            "the first {what} sent {} commands, and left the focus on {:?}, marked: {}, and not on {first:?}",
            app.ran,
            app.focus,
            app.is_marked
        );
        // Which holds the tool to it, as it is marked.
        focus(&window, &what);
    }
}

/// Where a click took its own control away, nothing shows where the focus fell. So Enter or Space marks that and sends nothing.
fn a_key_shows_where_it_fell<D: Driver<A>, A: App<Id: Debug>>(window: &mut D, on: &A::Id) {
    let page = window.used();
    let is_field = page.find(on).is_some_and(|it| it.kind.takes_text());
    let acts = |key: &Key| own::<A>(&page, on, &(*key).into()).is_some_and(|it| it > 0);
    let key = [Key::Enter, Key::Space].into_iter().find(acts);
    drop(page);
    let Some(key) = key.filter(|_| !is_field) else {
        return;
    };
    let ran = window.app().ran;
    window.press(key, Modifiers::NONE);
    settle(window);
    let app = window.app();
    assert!(
        app.ran == ran && app.focus.as_ref() == Some(on) && app.is_marked,
        "{key:?} pressed {on:?}, to which the focus fell by a click, and nothing showed that"
    );
}

/// Back, Tab stops once at each stop, against the order they are declared in, and comes round. Forward, it goes
/// to the next, or where the page sends it, and comes round too.
fn tab_goes_round<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) {
    let mut window = start::<D, A>(open);
    // The stops are found by their names, so those are held first, in the window that is open anyway.
    names_are_one(&window.app().page());
    if !has_stop(&window, &focus(&window, "it opened")) {
        // The program may start on a heading, which Tab passes by.
        window.tab(true);
        settle(&mut window);
    }
    let first = focus(&window, "it opened");
    let count = window.used().stops();
    for back in [true, false] {
        let mut seen = vec![first.clone()];
        loop {
            let from = focus(&window, "Tab");
            let due = {
                let page = window.used();
                let stops = declared(&page);
                let place = stops.iter().position(|id| *id == from);
                let step = if back { stops.len() - 1 } else { 1 };
                let next = place.map(|place| stops[(place + step) % stops.len()].clone());
                let detour = page.detour_from(&from).filter(|_| !back);
                detour.cloned().or(next)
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
    let count = window.used().stops();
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
        let stops = declared(&window.used());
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
            Mark::Fill(rect, color) => color.parts()[3] == 255 && rect.cut(&shown) == shown,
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
            && color.parts()[3] == 255
            && is_there
            && !app.marks[place + 1..].iter().any(hides)
            && app.drawn.iter().any(is_around)
    })
}

/// Where a key's command took the focus from one control to another, that one shows it: also one that Tab never comes to, such as a
/// region. Where it was given back out of view, as what closes gives it, there is nothing to see until a person goes there. Nor is
/// there where it was given back to a control on which nobody had met it: that is as it was, and the first key that would press it
/// shows it ([`Watched::meets`]).
fn leads_to_a_ring<A: App<Id: Debug>>(window: &impl Driver<A>, from: &A::Id, what: &str) {
    let app = window.app();
    let Some(now) = app.focus.as_ref().filter(|now| *now != from) else {
        return;
    };
    let mut own = app.drawn.iter().filter(|it| it.id == *now);
    let is_in_view = own.any(|it| it.shown.width() > 1.0 && it.shown.height() > 1.0);
    assert!(
        !is_in_view || app.is_still_unmet(now) || app.is_marked && has_ring(app, now),
        "focus: {what} took it to {now:?}, and nothing on the screen shows that"
    );
}

/// How many commands a press sends to the control with the focus, or `None` if the key isn't its own.
fn own<A: App>(page: &Page<'_, A::Id, A::Command>, focus: &A::Id, press: &Press) -> Option<usize> {
    let control = page.find(focus)?;
    let is_refused = control.refused.is_some();
    if let Kind::Slider(slider) = &control.kind {
        // At an end it has nowhere to go, and the key is its own all the same.
        let value = slider.after(press)?;
        return Some(usize::from(!is_refused && value != slider.now));
    }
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

/// Whether one of these lists shows this region itself, or its rows as the region's own, and so has its scroll bar at
/// the region's right. A region around that one has none.
fn is_shown_by<I: Clone + PartialEq + Hash, C: Clone>(
    page: &Page<'_, I, C>,
    id: &I,
    lists: &[&'static str],
) -> bool {
    let mut open = Vec::new();
    page.entries().any(|(entry, _)| match entry {
        Entry::Open(region, _) => {
            open.push(region);
            false
        }
        Entry::Close => {
            open.pop();
            false
        }
        Entry::Scrolls(list) | Entry::List(list, _) => {
            lists.contains(&list) && open.last() == Some(&id)
        }
        Entry::One(..) | Entry::Part(..) => false,
    })
}

/// Whether Tab stops at a control.
fn has_stop<A: App>(window: &impl Driver<A>, id: &A::Id) -> bool {
    let control = window.used().find(id);
    control.is_some_and(|control| control.stop == Stop::Tab)
}

/// Every stop of the window as it is now.
fn stops<A: App>(window: &impl Driver<A>) -> Vec<A::Id> {
    declared(&window.used())
}

/// Sends the focus to a control, and says whether it got there. That Tab does too is [`tab_goes_round`]'s to show.
fn go<A: App>(window: &mut impl Driver<A>, to: &A::Id) -> bool {
    window.app_mut().goes = Some(to.clone());
    settle(window);
    window.app().focus.as_ref() == Some(to)
}

/// Goes straight to a control that Tab stops at, as a person does by an accessibility tool, for a test that is about something
/// else than the way there. That Tab goes to each stop there is, in their order, is [`keep_page`]'s to show.
///
/// It isn't the program that sends the focus: what a person was typing would go on then, and take their next key.
///
/// # Panics
///
/// If Tab doesn't stop at it as the page is now, or the focus doesn't come to it.
#[track_caller]
pub fn go_to<A: App<Id: Debug>>(window: &mut impl Driver<A>, to: &A::Id) {
    assert!(stops(window).contains(to), "Tab doesn't stop at {to:?}");
    window.ask(Action::Focus, node_id(to));
    settle(window);
    let focus = window.app().focus.as_ref();
    assert!(focus == Some(to), "it is at {focus:?}, not {to:?}");
}

fn start_at<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>, stop: &A::Id) -> D {
    let mut window = start::<D, A>(open);
    assert!(go(&mut window, stop), "focus: never comes to {stop:?}");
    if !shows(&window, stop) {
        // What came as the page opened scrolled it away, and a key there only brings it back.
        window.tab(false);
        settle(&mut window);
        assert!(go(&mut window, stop), "focus: never back at {stop:?}");
    }
    window
}

/// Whether any of a control shows.
fn shows<A: App>(window: &impl Driver<A>, id: &A::Id) -> bool {
    let mut drawn = window.app().drawn.iter();
    drawn.any(|it| it.id == *id && it.shown.height() > 0.0)
}

/// At each stop, each key sends what [`key_sends_once`] says. Returns how often one did.
fn keys_send_once<D: Driver<A>, A: App<Id: Debug>>(open: &Open<'_, A>) -> usize {
    let all = stops(&start::<D, A>(open));
    let mut sent = 0;
    for stop in &all {
        let mut window = start_at::<D, A>(open, stop);
        for key in KEYS {
            // The same window goes on while the page has the same stops, and the focus can go back to this one.
            // A key that isn't its own may have scrolled it away, as Space does, and the next would only bring it back.
            let is_same = window.app().focus.as_ref() == Some(stop) || go(&mut window, stop);
            if !is_same || !shows(&window, stop) || stops(&window) != all {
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
        let (turns, is_stop) = {
            let page = window.used();
            let is_stop = page.find(&now).is_some_and(|it| it.is_stop);
            (page.takes_turns(&now) || is_stop, is_stop)
        };
        if turns && !repeated {
            // The press before may have put this in the place of another, and one on it is for nothing at first.
            wait(window);
        }
        let due = own::<A>(&window.used(), &now, &press);
        if due.is_some() && window.used().find(&now).is_some_and(|it| it.is_final) {
            // It may have moved as the key before this one was heard.
            window.stand();
        }
        let before = window.app().ran;
        // A key that isn't the control's own may be heard around it. Held, it goes on only where that is declared.
        let most = {
            let page = window.used();
            let mut around = page.keys().filter(|known| known.repeated);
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
        if ran > 0 {
            leads_to_a_ring(window, &now, &format!("{what} {key:?} on {now:?}"));
            shows_as_anew(window, &format!("{what} {key:?} on {now:?}"));
            if is_stop {
                // What started it again may stand there, and a press on that is for nothing at first.
                wait(window);
            }
        }
        sent += ran;
    }
    window.key(key, Modifiers::NONE, false);
    window.frame();
    sent
}

/// At each stop where a letter [stands for an arrow](Page::steered), it comes to what the arrow does, pressed and held: two
/// windows go on side by side, one by each. Returns how often that was compared, and that is never where letters don't steer.
fn a_letter_is_its_arrow<D, A>(open: &Open<'_, A>) -> usize
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let mut by_arrow = start::<D, A>(open);
    let mut by_letter = start::<D, A>(open);
    // Left opens nothing, and the last of them moves on: what one closes the next opens again.
    let letters = ['h', 'l', 'k', 'j'].map(Key::Char);
    let mut compared = 0;
    for stop in stops(&by_arrow) {
        for letter in letters {
            // One may be gone or refused by what the letters before did, in both alike.
            let is_there = stops(&by_arrow).contains(&stop);
            assert_eq!(stops(&by_letter).contains(&stop), is_there, "{stop:?}");
            if !is_there {
                continue;
            }
            // A person goes there, not the program: what they typed in a field that a letter led to is over then.
            go_to(&mut by_arrow, &stop);
            go_to(&mut by_letter, &stop);
            let arrow = by_letter.used().steered(&stop, letter.into()).key;
            if arrow == letter {
                continue;
            }
            for is_down in [true, true, false] {
                by_arrow.key(arrow, Modifiers::NONE, is_down);
                by_letter.key(letter, Modifiers::NONE, is_down);
                settle(&mut by_arrow);
                settle(&mut by_letter);
                let what = format!("letters: {letter:?} and {arrow:?} on {stop:?}");
                let (one, other) = (by_arrow.app(), by_letter.app());
                assert_eq!(one.sent, other.sent, "{what} send");
                assert_eq!(one.edits, other.edits, "{what} type");
                let at = |it: &Watched<A>| (it.focus.clone(), it.is_marked);
                assert_eq!(at(one), at(other), "{what} have the focus");
                let drawn = |it: &Watched<A>| -> Vec<(A::Id, Rect)> {
                    it.drawn
                        .iter()
                        .map(|it| (it.id.clone(), it.shown))
                        .collect()
                };
                assert!(drawn(one) == drawn(other), "{what} show another thing");
            }
            compared += 1;
        }
    }
    compared
}

/// A letter that means a command isn't typed as well, also where the command takes the focus to a field, and however
/// long its key is held.
fn letters_that_are_commands_type_nothing<D, A>(open: &Open<'_, A>)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let letters = |window: &D| -> Vec<char> {
        let page = window.used();
        page.shortcuts.iter().map(|it| it.character).collect()
    };
    let mut window = start::<D, A>(open);
    for letter in letters(&window) {
        let stops = window.used().stops();
        for _ in 0..stops {
            let app = window.app();
            let control = app.focus.as_ref().and_then(|id| window.used().find(id));
            let is_in_field = control.is_some_and(|control| control.kind.takes_text());
            if !is_in_field {
                break;
            }
            window.tab(true);
            settle(&mut window);
        }
        held_with_another_key_a_letter_is_no_command(&mut window, letter);
        let before = window.app().ran;
        let from = window.app().focus.clone();
        // An uppercase letter is one that is held with Shift.
        let held = Modifiers {
            shift: letter.is_uppercase(),
            ..Modifiers::NONE
        };
        for _ in 0..3 {
            window.key(Key::Char(letter), held, true);
            settle(&mut window);
        }
        window.key(Key::Char(letter), held, false);
        let app = window.app();
        let (ran, edits) = (app.ran - before, app.edits);
        assert!(
            (ran, edits) == (1, 0),
            "keys: {letter:?} sent {ran} commands, and was typed {edits} times"
        );
        if let Some(from) = from {
            leads_to_a_ring(&window, &from, &format!("the letter {letter:?}"));
        }
        window = start::<D, A>(open);
    }
}

/// A letter that means a command means none with Control, Alt, or Meta held, and types nothing. Where the page hears that
/// press as a key of its own, such as the one that copies, it does that and no more.
fn held_with_another_key_a_letter_is_no_command<D, A>(window: &mut D, letter: char)
where
    D: Driver<A>,
    A: App<Id: Debug, Command: PartialEq + Debug>,
{
    let (control, alt, meta) = (true, true, true);
    let none = Modifiers::NONE;
    for modifiers in [
        Modifiers { control, ..none },
        Modifiers { alt, ..none },
        Modifiers { meta, ..none },
    ] {
        let key = Key::Char(letter);
        // A page hears a command as Control on every system. So Command and C on a Mac, which copies, is Control and C here.
        let heard = if modifiers == D::COMMAND {
            Modifiers { control, ..none }
        } else {
            modifiers
        };
        let press = Press {
            modifiers: heard,
            ..key.into()
        };
        let is_known = window.used().keys().any(|known| *known == press);
        let on = window.app().focus.clone().filter(|_| is_known);
        let means = on.and_then(|on| window.used().pressed(&on, &press));
        let app = window.app();
        let (from, edits) = (app.sent.len(), app.edits);
        window.press(key, modifiers);
        settle(window);
        let app = window.app();
        let sent = &app.sent[from..];
        assert!(
            sent.iter().eq(&means) && app.edits == edits,
            "keys: {letter:?} with {modifiers:?} held sent {sent:?} in the place of {means:?}, and was typed {} times",
            app.edits - edits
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
        let control = first.used().find(id);
        control.is_some_and(|control| control.kind.takes_text())
    });
    for id in &fields {
        let mut window = start_at::<D, A>(open, id);
        let control = window.used().find(id);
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
        let control = window.used().find(id);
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

/// How many frames of a sixtieth of a second a double click takes on the system that this runs on.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is some 30"
)]
const DOUBLE: usize = (native_surface::DOUBLE_CLICK * 60.0) as usize;
/// A press that comes this many frames after a click is just still the second of a double click.
pub const WITHIN: usize = DOUBLE - 3;
/// A press that comes this many frames after a click is just no longer the second of a double click.
pub const PAST: usize = DOUBLE + 2;
/// After how many frames a control that can't be undone has stood long enough to be pressed.
const STOOD: u32 = 32;

/// Waits until a press is neither the second of a double click, nor for what stood there before.
fn wait<A: App>(window: &mut impl Driver<A>) {
    window.pass(Duration::from_secs_f64(native_surface::DOUBLE_CLICK) + FRAME_TIME * 2);
}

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
        let page = window.used();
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
        let which = page.which(&hit.id);
        let turns = page.takes_turns(&hit.id);
        let layers = page.layers().len();
        drop(page);
        let takes_focus = control.takes_focus();
        if control.starts || control.is_stop || turns {
            // The click before may have started what this one stops, or would start again, and a double click does neither.
            wait(&mut window);
        }
        if control.is_final {
            window.stand();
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
        let page = window.used();
        let is_moved =
            app.wants != before.1 || page.place(&hit.id).is_none() || !page.has_regions_of(&which);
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
        assert!(
            is_moved || !takes_focus || !app.is_put,
            "focus: a {what} took it to {now:?}, and a tool is told that nobody did"
        );
        sent += ran;
        let page = window.used();
        let has_fallen = takes_focus
            && window.app().wants == before.1
            && page.place(&hit.id).is_none()
            && page.layers().len() == layers
            && !page.take_turns(&hit.id, &now);
        drop(page);
        if has_fallen {
            a_key_shows_where_it_fell(&mut window, &now);
            // The key marked it, which the next click isn't to be blamed for.
            window = start::<D, A>(open);
        }
        if control.is_stop && ran > 0 {
            wait(&mut window);
        }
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
        missing = window.told(|heard| untold(&window, heard));
        if missing.is_none() {
            break;
        }
        window.frame();
    }
    if let Some(missing) = missing {
        panic!("accessibility: {missing}");
    }
    let lost = unplaced(&window);
    assert!(
        lost.is_empty(),
        "accessibility: told of, and not where: {}",
        lost.join("; ")
    );
    let app = window.app();
    let page = window.used();
    // Also what was there as the window opened.
    let live = controls(&page).into_iter().filter(|(id, control)| {
        control.node().role.live().is_some() && !control.name.is_empty() && !page.covers(id)
    });
    for (id, Control { name, .. }) in live {
        let is_announced = window.told(|heard| heard.announced().contains(&name.to_string()));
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

/// What a tool is told of without where it stands, though it doesn't say that it is [only
/// told](Control::is_only_told), which only what does nothing can be: a person who is led to it, by a screen reader's cursor or a magnifier, is led nowhere. A
/// row of a list is let be, for those out of view are told too, and what a node of a component's own is in says where.
fn unplaced<A: App<Id: Debug>>(window: &impl Driver<A>) -> Vec<String> {
    let page = window.used();
    window.told(|heard| {
        let is_lost = |id: &NodeId| heard.nodes.get(id).is_some_and(|it| it.bounds.is_none());
        let mut lost = Vec::new();
        for (entry, _) in page.entries() {
            if let Entry::Open(id, control) | Entry::One(id, control) = entry
                && !(control.is_only_told && matches!(control.kind, Kind::Inert))
                && is_lost(&node_id(id))
            {
                lost.push(format!("{id:?}, a {:?}", control.aria_role()));
            }
        }
        lost
    })
}

/// Every control that does something.
fn controls<I: Clone + PartialEq + Hash, C: Clone>(page: &Page<'_, I, C>) -> Vec<(I, Control<C>)> {
    let mut all = Vec::new();
    for (entry, _) in page.entries() {
        match entry {
            Entry::Open(id, control) | Entry::One(id, control) => {
                all.push((id.clone(), control.clone()))
            }
            Entry::List(_, many) => all.extend(each(many)),
            Entry::Close | Entry::Scrolls(_) | Entry::Part(..) => {}
        }
    }
    all.retain(|(_, control)| control.stop != Stop::Never || !matches!(control.kind, Kind::Inert));
    all
}

fn each<I, C>(many: &dyn Many<I, C>) -> impl Iterator<Item = (I, Control<C>)> {
    (0..many.count()).map(|index| (many.id(index), many.control(index)))
}

fn untold<A: App<Id: Debug>>(window: &impl Driver<A>, heard: &Heard) -> Option<String> {
    let reached = match heard.reached() {
        Ok(reached) => reached,
        Err(missing) => return Some(missing),
    };
    let page = window.used();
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
        stand(&mut window);
        fits(&window, width, &format!("{worn:?} at {width}"));
        // Where there is less room it may be gone, or under what opens then, which the program knows.
        let now = focus(&window, "a new width");
        let is_there = window.used().place(&before).is_some();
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
    let page = window.used();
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
        it.is_held || control.is_some_and(|it| it.refused.is_some() && !it.kind.takes_text())
    });
    let refused: Vec<Rect> = refused.map(|it| it.rect).collect();
    drop(page);
    if let Some(fault) = screen::apart(window) {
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
        // Of less than this no letter shows, only the room over a line or under it.
        if rect.cut(clip).height() < 4.0 {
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
                "{when}: {text:?} has a contrast of {found:.1}, {ink:?} on {behind:?}, at {rect:?} in {clip:?}"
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
        let takes_focus = (window.used().find(&it.id)).is_some_and(|control| control.takes_focus());
        let is_seen = it.shown.width() > 1.0 && it.shown.height() > 1.0;
        if takes_focus && is_seen && places.iter().all(|(_, id)| *id != it.id) {
            places.push((it.shown.center(), it.id.clone()));
        }
    }
    for (at, id) in places.into_iter().take(8) {
        window.click(at);
        window.press(Key::Left, Modifiers::NONE);
        let now = focus(&window, "a click and a key");
        let control = window.used().find(&now);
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
    let stops = window.used().stops().min(6);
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
        let [red, green, blue, _] = color.parts();
        0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue) + 0.05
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
    /// Whether it takes no press yet, and is to look so, since what it does [can't be taken
    /// back](native_interface::Control::is_final).
    is_held: bool,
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
    /// Whether any of it is in this color.
    pub fn has_ink(&self, color: Color) -> bool {
        self.inks.iter().any(|(ink, _)| *ink == color)
    }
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
    /// Whether the window put it there, and nobody has met it yet.
    is_put: bool,
    /// The control on which nobody had met it when it was there last, and whether it was given back to that since.
    unmet: Option<A::Id>,
    is_back: bool,
    /// The layers that were open in the last frame, and whether the program has the focus return since.
    layers: Vec<(A::Id, u64)>,
    returns: bool,
    /// Whether the last that a person did was by a key or a tool, and whether that was so before this frame too: what fell before
    /// the first key of a frame came was by none.
    is_by_key: bool,
    was_by_key: bool,
    /// Where the program last sent the focus since a frame was shown.
    asked: Option<A::Id>,
    /// The active option of the select whose list is open.
    active: Option<(A::Id, usize)>,
    /// The lists that had more than they showed in the last frame, and so a scroll bar.
    scrolled: Vec<&'static str>,
    drawn: Vec<Seen<A::Id>>,
    marks: Vec<Mark>,
    /// The window, when they were painted.
    window: Rect,
    shape: Option<Shape>,
    /// How often all was to be laid out anew.
    anew: u64,
    /// The window's time in the last frame, and in the first, in seconds.
    now: f64,
    opened: Option<f64>,
    started: Instant,
    took: Duration,
}

/// The lists that a page names.
struct Named {
    /// Those that show a region which nothing covers.
    scroll: Vec<&'static str>,
    /// All of them.
    all: Vec<&'static str>,
}

impl Named {
    fn of<I: Clone + PartialEq + Hash, C: Clone>(page: &Page<'_, I, C>) -> Self {
        let (mut scroll, mut all) = (Vec::new(), Vec::new());
        for (entry, cover) in page.entries() {
            match entry {
                Entry::Scrolls(name) => {
                    all.push(name);
                    scroll.extend(cover.is_none().then_some(name));
                }
                Entry::List(name, _) => all.push(name),
                _ => {}
            }
        }
        Self { scroll, all }
    }

    /// Holds that the page and the frame have the same lists, by name. Where they differ no key scrolls what is there, and no
    /// other rule sees it. A program is held to it in each frame that is watched, whatever a test asks of it.
    fn are_shown(&self, lists: &[&'static str]) {
        let unshown = self.scroll.iter().find(|name| !lists.contains(name));
        if let Some(name) = unshown {
            panic!(
                "the page says that {name:?} scrolls a region, and no list of that name is shown"
            );
        }
        let unnamed = lists.iter().find(|name| !self.all.contains(name));
        if let Some(name) = unnamed {
            panic!(
                "a list called {name:?} is shown, and the page doesn't say what region it scrolls"
            );
        }
    }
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
            is_put: false,
            unmet: None,
            is_back: false,
            layers: Vec::new(),
            returns: false,
            is_by_key: false,
            was_by_key: false,
            asked: None,
            active: None,
            scrolled: Vec::new(),
            drawn: Vec::new(),
            marks: Vec::new(),
            window: Rect::sized(Point::ZERO, 0.0, 0.0),
            shape: None,
            anew: 0,
            now: 0.0,
            opened: None,
            started: Instant::now(),
            took: Duration::ZERO,
        }
    }

    /// Holds that a tool is told of the window only where the focus may be unmet: not where the program sent it itself, nor where
    /// it went by a key or a tool's act that wasn't the first after the pointer, unless that gave it back to where nobody had met it
    /// before, as what closes does, or [`Effect::Return`]. It goes by what was done and asked for, and not by what the toolkit makes of
    /// that.
    fn meets(&mut self, now: Option<&A::Id>, is_unmet: bool, has_closed: bool) {
        let is_asked = self.asked.take().as_ref().is_some_and(|it| Some(it) == now);
        let has_gone = self.focus.is_some() && self.focus.as_ref() != now;
        let gives_back = std::mem::take(&mut self.returns) || has_closed;
        let is_before = self.unmet.is_some() && self.unmet.as_ref() == now;
        if has_gone {
            self.is_back = is_before && gives_back;
        }
        let was_taken = has_gone && !self.is_back && self.is_by_key && self.was_by_key;
        if is_unmet {
            self.unmet = now.cloned();
        } else if is_before {
            self.unmet = None;
        }
        assert!(
            !is_unmet || !is_asked && !was_taken,
            "focus: a key took it where it is, or the program did, and a tool is told that nobody met it there"
        );
    }

    /// Whether the focus was given back to this control, where nobody had met it before, nor has since.
    fn is_still_unmet(&self, id: &A::Id) -> bool {
        self.is_back && self.unmet.as_ref() == Some(id)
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

    fn ground(&self) -> Option<Color> {
        self.app.ground()
    }

    fn begin(&mut self, input: &Input, pressing: Pressing, backend: &mut dyn Backend) {
        self.started = Instant::now();
        self.now = input.time;
        self.opened.get_or_insert(input.time);
        let by_key = |event: &Event| match event {
            Event::Key(_) | Event::Tab { .. } | Event::Asked(..) | Event::AskedValue(..) => {
                Some(true)
            }
            Event::Travel { by_key, .. } => Some(*by_key),
            Event::Down { .. } => Some(false),
            _ => None,
        };
        let mut acts = input.events.iter().filter_map(by_key).peekable();
        self.was_by_key = self.is_by_key;
        if acts.peek().is_some() {
            self.is_by_key = acts.all(|it| it);
        }
        self.app.begin(input, pressing, backend);
    }

    fn page(&self) -> Page<'_, A::Id, A::Command> {
        self.app.page()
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
        let named = Named::of(&self.app.page());
        let anew = self.anew;
        let app = &mut self.app;
        let (eyes, view) = ui.show_through(|own| Eyes::new(own, window, anew), |ui| app.show(ui));
        named.are_shown(&view.lists);
        self.marks = eyes.marks;
        self.window = window;
        if let Some(ground) = self.app.ground() {
            let is_ground = |mark: &Mark| matches!(mark, Mark::Fill(rect, color) if *rect == window && *color == ground);
            let has_ground = self.marks.iter().any(is_ground);
            assert!(
                has_ground,
                "ground: it says that it fills the window with {ground:?}, and doesn't"
            );
        }
        self.shape = eyes.shape;
        self.took = self.started.elapsed();
        self.due = view.edits;
        let page = self.app.page();
        let layers: Vec<_> = page
            .layers()
            .iter()
            .map(|it| (it.id.clone(), it.key))
            .collect();
        drop(page);
        let has_closed = self.layers.iter().any(|it| !layers.contains(it));
        self.layers = layers;
        self.meets(view.focus, view.is_put && !view.is_marked, has_closed);
        self.focus = view.focus.cloned();
        self.is_marked = view.is_marked;
        self.is_put = view.is_put;
        self.active = view.active.map(|(id, active)| (id.clone(), active));
        self.scrolled = view.scrolled;
        let place = |it: &&Drawn<A::Id>| Seen {
            id: it.id.clone(),
            rect: it.rect,
            shown: it.shown,
            part: it.part,
            drags: it.drags,
            is_held: false,
        };
        self.drawn = view.drawn.iter().map(place).collect();
        for it in &mut self.drawn {
            let is_final = ui.control(&it.id).is_some_and(|it| it.is_final);
            it.is_held = is_final && !ui.is_told_ready(&it.id);
        }
        let page = self.app.page();
        rows_stop_nothing::<A>(&page, &self.drawn);
        only_buttons_start::<A>(&page, &self.drawn);
    }

    fn landed(&mut self, command: A::Command, backend: &mut dyn Backend) {
        // No person asked for it, so it's none of what a press or a click sent.
        self.app.landed(command, backend);
    }

    fn events(&mut self) -> Vec<Effect<A::Id>> {
        let mut events = self.app.events();
        self.wants += events.len();
        events.extend(self.goes.take().map(Effect::Focus));
        let asked = events.iter().rev().find_map(|it| match it {
            Effect::Focus(id) | Effect::Restore(id) => Some(id.clone()),
            Effect::Return { .. } => None,
        });
        self.asked = asked.or(self.asked.take());
        self.returns |= events.iter().any(|it| matches!(it, Effect::Return { .. }));
        events
    }
}

/// Hands everything on to a backend, and remembers what was asked for.
struct Eyes<'a> {
    backend: &'a mut dyn Backend,
    clip: Rect,
    marks: Vec<Mark>,
    shape: Option<Shape>,
    /// Which fonts it says there are, besides the backend's.
    anew: u64,
}

impl<'a> Eyes<'a> {
    fn new(backend: &'a mut dyn Backend, clip: Rect, anew: u64) -> Self {
        Self {
            anew,
            backend,
            clip,
            marks: Vec::new(),
            shape: None,
        }
    }
}

/// Where a text shows first: at its first letter, and where that is cut off, at what shows of it, since what is behind it is cut
/// off alike.
fn first_shown(rect: Rect, clip: &Rect) -> Point {
    let shown = rect.cut(clip);
    let middle = rect.top + rect.height().min(16.0) / 2.0;
    Point::new(
        (rect.left + 1.0).min(shown.right - 0.1).max(shown.left),
        middle.min(shown.bottom - 0.1).max(shown.top),
    )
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
        let alpha = u32::from(color.parts()[3]);
        let mixed = u32::from(color_part) * alpha + u32::from(behind) * (255 - alpha);
        u8::try_from(mixed / 255).unwrap_or(u8::MAX)
    };
    let [red, green, blue, _] = color.parts();
    let [under_red, under_green, under_blue, alpha] = behind.parts();
    Color::rgba(
        part(red, under_red),
        part(green, under_green),
        part(blue, under_blue),
        alpha,
    )
}

impl Backend for Eyes<'_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        self.backend.lay(job)
    }
    fn fonts(&self) -> u64 {
        self.backend.fonts().wrapping_add(self.anew << 32)
    }
    fn scale(&self) -> f32 {
        self.backend.scale()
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
        let behind = behind(&self.marks, first_shown(rect, &self.clip));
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
    fn pick(&mut self, dialog: Option<Dialog>) {
        self.backend.pick(dialog);
    }
    fn is_picking(&self) -> bool {
        self.backend.is_picking()
    }
    fn is_placing(&self) -> bool {
        self.backend.is_placing()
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
    use super::{Duration, Point, Rect, first_shown, is_shared, limit_on};

    /// What lies behind a text is looked for where the text shows, however it is cut off.
    #[test]
    fn a_text_s_first_place_is_one_where_it_shows() {
        let text = Rect::new(10.0, 10.0, 110.0, 30.0);
        let whole = Rect::new(0.0, 0.0, 200.0, 200.0);
        assert_eq!(first_shown(text, &whole), Point::new(11.0, 18.0));
        for clip in [
            Rect {
                left: 50.0,
                ..whole
            },
            Rect {
                right: 10.5,
                ..whole
            },
            Rect { top: 25.0, ..whole },
            Rect {
                bottom: 12.0,
                ..whole
            },
            Rect::new(50.0, 25.0, 51.0, 26.0),
        ] {
            let at = first_shown(text, &clip);
            assert!(clip.contains(at) && text.contains(at), "{clip:?}: {at:?}");
        }
    }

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
