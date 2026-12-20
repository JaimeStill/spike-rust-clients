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
}

/// Everything painted: the lines in order, and the boxes of the highlight.
pub struct Painted {
    pub lines: Vec<Line>,
    pub marks: Vec<Rect>,
    pub left: f32,
}

pub fn painted(reading: &Reading) -> Painted {
    let mut painted = Painted {
        lines: Vec::new(),
        marks: Vec::new(),
        left: f32::MAX,
    };
    let color = reading.state().theme.colors.selection;
    let mut texts = 0;
    for clipped in &reading.output().shapes {
        collect(&clipped.shape, color, &mut texts, &mut painted);
    }
    let lefts = painted.lines.iter().map(|line| line.rect.left());
    painted.left = lefts.fold(f32::MAX, f32::min);
    painted
}

fn collect(shape: &Shape, color: Color32, texts: &mut usize, painted: &mut Painted) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                collect(shape, color, texts, painted);
            }
        }
        Shape::Rect(rect) if rect.fill == color => painted.marks.push(rect.rect),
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
                painted.lines.push(Line {
                    letters,
                    rect: Rect::from_min_max(start, pos2(end, *y.end())),
                    text: *texts,
                });
            }
            *texts += 1;
        }
        _ => {}
    }
}

impl Painted {
    /// Reads the highlighted letters as a person would: lines that touch are lines, those with space
    /// between are paragraphs, and words side by side are cells.
    pub fn highlighted(&self) -> String {
        let mut read = String::new();
        for (index, line) in self.lines.iter().enumerate() {
            let marks: Vec<&Rect> = self
                .marks
                .iter()
                .filter(|mark| (mark.center().y - line.rect.center().y).abs() < 1.0)
                .collect();
            let chosen = line.letters.iter().filter(|(_, rect)| {
                let middle = rect.center().x;
                marks.iter().any(|mark| mark.x_range().contains(middle))
            });
            read.extend(chosen.map(|(letter, _)| *letter));
            let broken = marks.iter().any(|mark| {
                (mark.left() - line.rect.right()).abs() < 0.1 && (mark.width() - 6.0).abs() < 0.1
            });
            if broken {
                read += &self.between(index);
            }
        }
        read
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
