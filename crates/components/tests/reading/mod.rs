//! A transcript in a window without a screen, with a pointer, and eyes that read what is painted.
#![allow(dead_code, reason = "each test file uses some of it")]

use eframe::egui::{
    Color32, Event, Key, Modifiers, MouseWheelUnit, OutputCommand, PointerButton, Pos2, Rect,
    Shape, TouchPhase, Ui, Vec2, pos2, vec2,
};
use egui_kittest::Harness;
use native_components::{Theme, Transcript};
use native_markdown::Command;

pub const ANSWER: &str = include_str!("../../../../bakeoff/fixture/answer.md");

/// What the window shows.
pub struct Window {
    pub transcript: Transcript,
    pub theme: Theme,
    pub installed: Option<Theme>,
    pub opened: Vec<String>,
}

pub type Reading = Harness<'static, Window>;

pub fn open(size: Vec2, transcript: Transcript) -> Reading {
    let window = Window {
        transcript,
        theme: Theme::new(false),
        installed: None,
        opened: Vec::new(),
    };
    let show = |ui: &mut Ui, window: &mut Window| {
        if window.installed.is_none() {
            Theme::prepare(ui.ctx());
        }
        if window.installed != Some(window.theme) {
            window.theme.install(ui.ctx());
            window.installed = Some(window.theme);
            ui.ctx().request_repaint();
        }
        let theme = window.theme;
        for command in window.transcript.show(ui, &theme) {
            if let Some(Command::Open(target)) = window.transcript.run(ui.ctx(), command) {
                window.opened.push(target.to_string());
            }
        }
    };
    let mut reading = Harness::builder()
        .with_size(size)
        .with_step_dt(0.016)
        .with_max_steps(5000)
        .allow_missing_glyphs()
        .build_ui_state(show, window);
    reading.run_steps(3);
    reading
}

pub fn press(reading: &Reading, at: Pos2, modifiers: Modifiers) {
    button(reading, at, true, modifiers);
}

pub fn let_go(reading: &Reading, at: Pos2) {
    button(reading, at, false, Modifiers::NONE);
}

fn button(reading: &Reading, pos: Pos2, pressed: bool, modifiers: Modifiers) {
    reading.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    });
}

pub fn move_to(reading: &Reading, at: Pos2) {
    reading.event(Event::PointerMoved(at));
}

pub fn wheel(reading: &Reading, distance: f32) {
    reading.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, distance),
        phase: TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
}

pub fn key(reading: &mut Reading, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        reading.event(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        });
        reading.step();
    }
}

/// What a copy puts on the clipboard.
pub fn copied(reading: &mut Reading) -> String {
    reading.event(Event::Copy);
    reading.step();
    let commands = &reading.output().platform_output.commands;
    let texts = commands.iter().find_map(|command| match command {
        OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    });
    texts.unwrap_or_default()
}

/// A line of text as painted.
pub struct Line {
    /// Its letters, each with where it is.
    pub letters: Vec<(char, Rect)>,
    pub rect: Rect,
    /// Which of the painted texts it's in.
    pub text: usize,
    /// What of the window it was painted in, and after how many shapes.
    clip: Rect,
    order: usize,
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

pub fn painted(reading: &Reading) -> Painted {
    let mut painted = Painted {
        lines: Vec::new(),
        fills: Vec::new(),
        left: f32::MAX,
    };
    let color = reading.state().theme.colors.selection;
    let (mut texts, mut order) = (0, 0);
    for clipped in &reading.output().shapes {
        let mut eye = Eye {
            clip: clipped.clip_rect,
            color,
            texts: &mut texts,
            order: &mut order,
            painted: &mut painted,
        };
        eye.collect(&clipped.shape);
    }
    let lefts = painted.lines.iter().map(|line| line.rect.left());
    painted.left = lefts.fold(f32::MAX, f32::min);
    painted
}

struct Eye<'a> {
    clip: Rect,
    color: Color32,
    texts: &'a mut usize,
    order: &'a mut usize,
    painted: &'a mut Painted,
}

impl Eye<'_> {
    fn collect(&mut self, shape: &Shape) {
        *self.order += 1;
        match shape {
            Shape::Vec(shapes) => {
                for shape in shapes {
                    self.collect(shape);
                }
            }
            Shape::Rect(rect) if rect.fill.a() > 0 => self.painted.fills.push(Fill {
                rect: rect.rect.intersect(self.clip),
                order: *self.order,
                marks: rect.fill == self.color,
            }),
            // What has a color of its own is painted again in another where it's selected.
            Shape::Text(text) if text.override_text_color.is_none() => {
                for row in &text.galley.rows {
                    let at = text.pos + row.pos.to_vec2();
                    let y = at.y..=at.y + row.row.size.y;
                    let letters: Vec<_> = row
                        .row
                        .glyphs
                        .iter()
                        .map(|glyph| {
                            let x = at.x + glyph.pos.x;
                            let x = x..=x + glyph.advance_width;
                            (glyph.chr, Rect::from_x_y_ranges(x, y.clone()))
                        })
                        .collect();
                    let start = pos2(at.x, at.y);
                    let end = letters.last().map_or(at.x, |(_, rect)| rect.right());
                    self.painted.lines.push(Line {
                        letters,
                        rect: Rect::from_min_max(start, pos2(end, *y.end())),
                        text: *self.texts,
                        clip: self.clip,
                        order: *self.order,
                    });
                }
                *self.texts += 1;
            }
            _ => {}
        }
    }
}

/// A line's letters, whether each is highlighted, and whether its line break is.
type Seen = (Vec<(char, bool)>, bool);

impl Painted {
    /// Whether a place across a line is highlighted, from the line's top to its bottom, as far as it shows.
    /// `None` where too little of the line shows to say.
    fn is_lit(&self, line: &Line, x: f32) -> Option<bool> {
        let shown = line.rect.y_range().intersection(line.clip.y_range());
        if shown.span() < 4.0 {
            return None;
        }
        let top = |y: f32| {
            let at = pos2(x, y);
            let over = self.fills.iter().filter(|fill| fill.rect.contains(at));
            let top = over.max_by_key(|fill| fill.order);
            top.is_some_and(|fill| fill.marks && fill.order < line.order)
        };
        let lit = [shown.min + 1.0, shown.center(), shown.max - 1.0].map(top);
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
            Some((*letter, lit))
        });
        let letters = letters.collect::<Option<Vec<_>>>()?;
        let broken = self.fills.iter().any(|fill| {
            let mark = fill.rect;
            fill.marks
                && line.rect.y_range().contains(mark.center().y)
                && (mark.left() - line.rect.right()).abs() < 0.1
                && (mark.width() - 6.0).abs() < 0.1
        });
        let broken = broken && self.is_lit(line, line.rect.right() + 3.0)?;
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
            read.extend(chosen.map(|(letter, _)| *letter));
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
            let off = b.rect.min - a.rect.min;
            off.x.abs() < 0.1
                && (off.y - down).abs() < 0.6
                && a.letters.len() == b.letters.len()
                && a.letters.iter().zip(&b.letters).all(|(a, b)| a.0 == b.0)
        };
        let find = |line: &Line, down: f32| whole.lines.iter().find(|it| same(line, it, down));
        let downs = whole
            .lines
            .iter()
            .map(|it| it.rect.top() - first.rect.top());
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
        let beside = |a: &Line, b: &Line| {
            let shared = a.rect.y_range().intersection(b.rect.y_range());
            shared.span() > 2.0 && a.text != b.text
        };
        let letters = |line: &Line| line.letters.iter().map(|(letter, _)| *letter).collect();
        let marks = |line: &Line| {
            let letters: String = letters(line);
            letters == "•"
                || letters
                    .strip_suffix('.')
                    .is_some_and(|it| it.parse::<u32>().is_ok())
        };
        if beside(line, next) && line.rect.right() < next.rect.left() + 0.5 {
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
        let indent = ((next.rect.left() - self.left + 1.0) / 26.0) as usize;
        let gap = next.rect.top() - line.rect.bottom();
        let lines = if gap < 5.0 { "\n" } else { "\n\n" };
        lines.to_owned() + &"  ".repeat(indent)
    }

    /// The place between two letters, shown by a bar in some words that stand on one line.
    pub fn find(&self, words: &str) -> Pos2 {
        let bar = words.chars().position(|letter| letter == '|').unwrap_or(0);
        let words = words.replace('|', "");
        for line in &self.lines {
            let letters: String = line.letters.iter().map(|(letter, _)| *letter).collect();
            if let Some(at) = letters.find(&words) {
                let at = letters[..at].chars().count() + bar;
                let y = line.rect.center().y;
                return line.letters.get(at).map_or_else(
                    || pos2(line.rect.right(), y),
                    |(_, rect)| pos2(rect.left(), y),
                );
            }
        }
        panic!("'{words}' isn't painted")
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
