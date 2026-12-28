//! A transcript in a window without a screen, with a pointer, and eyes that read what is painted.
use native_components::{Command, Grip, Inside, LinkKey, Names, Theme};
use native_contract::{Driver, Ink, Mark, Watched, look};
use native_frame::App;
use native_surface::{Backend, Input, Point, Rect, Wheel};
use native_view::{Page, Pressing, Ui};

/// Makes a test on egui, which is what ships, of a function that takes a backend.
macro_rules! on_egui {
    ($($test:ident),* $(,)?) => {
        mod on_egui {
            $(#[test]
            fn $test() {
                super::$test::<native_egui::testing::Contract<_>>();
            })*
        }
    };
}

/// Makes a test on each backend, for the contract and the example, which show that the interface isn't egui's own.
macro_rules! on_each_backend {
    ($($test:ident),* $(,)?) => {
        mod on_egui {
            $(#[test]
            fn $test() {
                super::$test::<native_egui::testing::Contract<_>>();
            })*
        }
        mod on_headless {
            $(#[test]
            fn $test() {
                super::$test::<native_headless::Window<_>>();
            })*
        }
    };
}

/// Runs each test on egui, with the keys of a Mac and with those of any other system, on whichever it runs. For a
/// test in which a person selects or copies by the keyboard.
macro_rules! on_each_system {
    ($($test:ident),* $(,)?) => {
        on_each_system!(@egui_as_a_mac native_egui::testing::Contract<_, true>; $($test)*);
        on_each_system!(@egui_as_another native_egui::testing::Contract<_, false>; $($test)*);
    };
    (@$on:ident $driver:ty; $($test:ident)*) => {
        mod $on {
            $(#[test]
            fn $test() {
                super::$test::<$driver>();
            })*
        }
    };
}

/// Comes to the window's first control, as a person does: by one Tab.
pub fn arrive<A: App>(window: &mut impl Driver<A>) {
    window.tab(false);
    window.frame();
    window.rest();
}

pub const ANSWER: &str = include_str!("../../../../../bakeoff/fixture/answer.md");

/// What the window has for a person to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Whole,
    Link(LinkKey),
    /// What opens and folds a message.
    Fold(u64),
    /// What selects by touch.
    Grip(Grip),
}

pub type Transcript = native_components::Transcript<Id>;

pub fn transcript() -> Transcript {
    let read = |id: &Id| match id {
        Id::Link(link) => Some(Inside::Link(*link)),
        Id::Fold(message) => Some(Inside::Fold(*message)),
        Id::Whole | Id::Grip(_) => None,
    };
    let names = Names {
        whole: Id::Whole,
        link: Id::Link,
        fold: Id::Fold,
        touch: Id::Grip,
        read,
    };
    Transcript::new("test", names)
}

/// What the window shows.
pub struct Window {
    pub transcript: Transcript,
    pub theme: Theme,
    pub opened: Vec<String>,
    /// What a program asks for in the next frame.
    pub asked: Vec<Command>,
}

impl App for Window {
    type Id = Id;
    type Command = Command;

    fn begin(&mut self, _input: &Input, _pressing: Pressing, backend: &mut dyn Backend) {
        for command in std::mem::take(&mut self.asked) {
            self.run(command, backend);
        }
    }

    fn page(&self) -> Page<'_, Id, Command> {
        let mut page = Page::default();
        self.transcript.declare(&mut page, |command| command);
        page
    }

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        if let Some(Command::Open(lead)) = self.transcript.run(command, backend) {
            self.opened.push(lead.url().to_owned());
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let rect = ui.window();
        self.transcript.show(ui, &self.theme, rect);
    }
}

pub fn open<D: Driver<Window>>(size: (f32, f32), transcript: Transcript) -> D {
    let window = Window {
        transcript,
        theme: usual(false),
        opened: Vec::new(),
        asked: Vec::new(),
    };
    let mut reading = D::open(size, Watched::new(window));
    reading.frame();
    reading
}

/// What is shown.
pub fn shown(reading: &impl Driver<Window>) -> &Window {
    &reading.app().app
}

/// It, to change.
pub fn change(reading: &mut impl Driver<Window>) -> &mut Window {
    &mut reading.app_mut().app
}

pub fn frames(reading: &mut impl Driver<Window>, count: usize) {
    for _ in 0..count {
        reading.frame();
    }
}

/// Two fingers that move as far as this.
pub fn fingers(points: f32) -> Wheel {
    Wheel { lines: 0.0, points }
}

/// What a copy puts on the clipboard.
pub fn copied(reading: &mut impl Driver<Window>) -> String {
    reading.copy().unwrap_or_default()
}

/// A line of text as painted.
pub struct Line {
    /// Its letters, each with where it is.
    pub letters: Vec<(String, Rect)>,
    pub rect: Rect,
    /// Which of the painted texts it's in.
    pub text: usize,
    /// What of the window it was painted in, and after how many shapes.
    clip: Rect,
    order: usize,
}

impl Line {
    pub fn words(&self) -> String {
        self.letters
            .iter()
            .map(|(letter, _)| letter.as_str())
            .collect()
    }
}

/// A filled box, as far as its clip let it show.
struct Fill {
    rect: Rect,
    order: usize,
    /// Whether it has the highlight's color.
    marks: bool,
}

/// Everything painted: the lines, and the boxes before and after them, in order.
pub struct Painted {
    pub lines: Vec<Line>,
    fills: Vec<Fill>,
    pub left: f32,
}

/// Reads what is on the screen: the boxes as they are there, and the texts whose every letter was found there.
pub fn painted(reading: &impl Driver<Window>) -> Painted {
    let mut painted = Painted {
        lines: Vec::new(),
        fills: Vec::new(),
        left: f32::MAX,
    };
    let color = shown(reading).theme.primary.tint;
    for (order, out) in reading.screen().iter().enumerate() {
        // A lower one is the line under a link.
        if let Ink::Fill(rect, fill) = &out.what
            && rect.height() > 3.0
        {
            painted.fills.push(Fill {
                rect: rect.cut(&out.clip),
                order,
                marks: *fill == color,
            });
        }
    }
    let mut texts = 0;
    let orders = look(reading, "to be read");
    for (order, mark) in orders.into_iter().zip(reading.app().marks()) {
        match mark {
            // What has a color of its own is painted again in another where it's selected.
            Mark::Text(text) if text.color.is_none() => {
                for line in &text.lines {
                    let (top, bottom) = (text.rect.top + line.top, text.rect.top + line.bottom);
                    let letters = line.stops.windows(2).map(|ends| {
                        let [(from, left), (to, right)] = [ends[0], ends[1]];
                        let x = text.rect.left;
                        let rect = Rect::new(x + left, top, x + right, bottom);
                        (text.text[from..to].to_owned(), rect)
                    });
                    let letters: Vec<_> = letters.collect();
                    let end = letters
                        .last()
                        .map_or(text.rect.left, |(_, rect)| rect.right);
                    painted.lines.push(Line {
                        letters,
                        rect: Rect::new(text.rect.left, top, end, bottom),
                        text: texts,
                        clip: text.clip,
                        order,
                    });
                }
                texts += 1;
            }
            _ => {}
        }
    }
    let lefts = painted.lines.iter().map(|line| line.rect.left);
    painted.left = lefts.fold(f32::MAX, f32::min);
    painted
}

/// How much of their height two boxes share.
fn beside(a: &Rect, b: &Rect) -> f32 {
    a.bottom.min(b.bottom) - a.top.max(b.top)
}

/// A line's letters, whether each is highlighted, and whether its line break is.
type Seen = (Vec<(String, bool)>, bool);

impl Painted {
    /// Whether a place across a line is highlighted, from the line's top to its bottom, as far as it shows.
    /// `None` where too little of the line shows to say.
    fn is_lit(&self, line: &Line, x: f32) -> Option<bool> {
        let shown = line.rect.cut(&line.clip);
        if beside(&line.rect, &line.clip) < 4.0 {
            return None;
        }
        let top = |y: f32| {
            let at = Point::new(x, y);
            let over = self.fills.iter().filter(|fill| fill.rect.contains(at));
            let top = over.max_by_key(|fill| fill.order);
            top.is_some_and(|fill| fill.marks && fill.order < line.order)
        };
        let lit = [shown.top + 1.0, shown.center().y, shown.bottom - 1.0].map(top);
        assert!(
            lit == [lit[0]; 3],
            "a line is highlighted in part of its height: {lit:?} at {x} in {:?}",
            line.rect
        );
        Some(lit[0])
    }

    fn seen(&self, line: &Line) -> Option<Seen> {
        let letters = line.letters.iter().map(|(letter, rect)| {
            let lit = self.is_lit(line, rect.center().x)?;
            Some((letter.clone(), lit))
        });
        let letters = letters.collect::<Option<Vec<_>>>()?;
        let broken = self.fills.iter().any(|fill| {
            let mark = fill.rect;
            fill.marks
                && (line.rect.top..=line.rect.bottom).contains(&mark.center().y)
                && (mark.left - line.rect.right).abs() < 0.1
                && (mark.width() - 6.0).abs() < 0.1
        });
        let broken = broken && self.is_lit(line, line.rect.right + 3.0)?;
        Some((letters, broken))
    }

    /// Reads the highlighted letters as a person would: lines that touch are lines, those with space
    /// between are paragraphs, and words side by side are cells.
    pub fn highlighted(&self) -> String {
        let mut read = String::new();
        for (index, line) in self.lines.iter().enumerate() {
            let Some((letters, broken)) = self.seen(line) else {
                continue;
            };
            let chosen = letters.iter().filter(|(_, lit)| *lit);
            read.extend(chosen.map(|(letter, _)| letter.as_str()));
            if broken {
                read += &self.between(index);
            }
        }
        read
    }

    /// Finds what shows here in a window that shows everything, and asserts that the same letters are
    /// highlighted in both. Returns how many that are.
    pub fn assert_part_of(&self, whole: &Self, told: &str) -> usize {
        let shown: Vec<(&Line, Seen)> = (self.lines.iter())
            .filter_map(|line| Some((line, self.seen(line)?)))
            .collect();
        let Some((first, _)) = shown.first() else {
            panic!("nothing shows: {told}");
        };
        let same = |a: &Line, b: &Line, down: f32| {
            (b.rect.left - a.rect.left).abs() < 0.1
                && (b.rect.top - a.rect.top - down).abs() < 0.6
                && a.letters.len() == b.letters.len()
                && a.letters.iter().zip(&b.letters).all(|(a, b)| a.0 == b.0)
        };
        let find = |line: &Line, down: f32| whole.lines.iter().find(|it| same(line, it, down));
        let downs = whole.lines.iter().map(|it| it.rect.top - first.rect.top);
        let mut places: Vec<f32> = downs
            .filter(|down| shown.iter().all(|(line, _)| find(line, *down).is_some()))
            .collect();
        places.dedup_by(|a, b| (*a - *b).abs() < 0.6);
        assert_eq!(places.len(), 1, "where is this view? {told}");
        let mut lit = 0;
        for (line, seen) in &shown {
            let expected = find(line, places[0]).and_then(|line| whole.seen(line));
            assert_eq!(Some(seen), expected.as_ref(), "{told}");
            lit += seen.0.iter().filter(|(_, lit)| *lit).count();
        }
        lit
    }

    /// What stands between a line and the next.
    fn between(&self, index: usize) -> String {
        let line = &self.lines[index];
        let Some(next) = self.lines.get(index + 1) else {
            return String::new();
        };
        if line.text == next.text {
            return "\n".to_owned();
        }
        let beside = |a: &Line, b: &Line| beside(&a.rect, &b.rect) > 2.0 && a.text != b.text;
        let marks = |line: &Line| {
            let letters = line.words();
            letters == "•"
                || letters
                    .strip_suffix('.')
                    .is_some_and(|it| it.parse::<u32>().is_ok())
        };
        if beside(line, next) && line.rect.right < next.rect.left + 0.5 {
            return if marks(line) { " " } else { "\t" }.to_owned();
        }
        let celled = |index: usize| {
            let line = &self.lines[index];
            let near = index.saturating_sub(4)..(index + 5).min(self.lines.len());
            let mut near = near.map(|near| &self.lines[near]);
            near.any(|other| beside(line, other) && !marks(line) && !marks(other))
        };
        if celled(index) && celled(index + 1) {
            return "\n".to_owned();
        }
        let indent = ((next.rect.left - self.left + 1.0) / 26.0) as usize;
        let gap = next.rect.top - line.rect.bottom;
        let lines = if gap < 5.0 { "\n" } else { "\n\n" };
        lines.to_owned() + &"  ".repeat(indent)
    }

    /// The place between two letters, shown by a bar in some words that stand on one line.
    pub fn find(&self, words: &str) -> Point {
        let bar = words.chars().position(|letter| letter == '|').unwrap_or(0);
        let words = words.replace('|', "");
        for line in &self.lines {
            let letters = line.words();
            if let Some(at) = letters.find(&words) {
                let at = letters[..at].chars().count() + bar;
                let y = line.rect.center().y;
                return line.letters.get(at).map_or_else(
                    || Point::new(line.rect.right, y),
                    |(_, rect)| Point::new(rect.left, y),
                );
            }
        }
        panic!("'{words}' isn't painted")
    }

    /// The place before a byte of a text without line breaks, by where its lines have it.
    pub fn stop(&self, text: &str, at: usize) -> Point {
        for own in 0..self.lines.len() {
            let lines = || self.lines.iter().filter(move |line| line.text == own);
            if lines().map(Line::words).collect::<String>() != text {
                continue;
            }
            let mut seen = 0;
            for line in lines() {
                for (letter, rect) in &line.letters {
                    if seen == at {
                        return Point::new(rect.left, rect.center().y);
                    }
                    seen += letter.len();
                }
            }
        }
        panic!("no letter starts at {at} of '{text}'")
    }
}

/// Numbers that look random, and are the same in each run.
pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % limit as u64) as usize
    }

    pub fn within(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.below(10_000) as f32 / 10_000.0
    }
}

thread_local! {
    /// The shipped default set's theme in each scheme, at the usual text size in a wide window:
    /// resolving takes some milliseconds unoptimized, so each is made once a thread.
    static USUAL: [Theme; 2] = {
        let sets = native_components::tokens::Sets::shipped()
            .unwrap_or_else(|notice| panic!("the shipped default: {notice}"));
        [native_components::tokens::Scheme::Light, native_components::tokens::Scheme::Dark].map(|scheme| {
            let choice = native_components::tokens::Choice::default();
            Theme::new(&sets.resolve(&choice, scheme), Theme::TEXT, 1280.0)
        })
    };
}

/// The light theme of the shipped default set, or the dark one, as most tests draw with.
pub fn usual(dark: bool) -> Theme {
    USUAL.with(|both| both[usize::from(dark)].clone())
}
