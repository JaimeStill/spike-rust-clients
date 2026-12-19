//! Random drags over the answer: what is copied must be what is highlighted.

use bakeoff_egui::model::screen::Screen;
use bakeoff_egui::ui::{Options, Sample};
use eframe::egui::{
    Color32, Event, Modifiers, MouseWheelSource, MouseWheelUnit, OutputCommand, PointerButton,
    Pos2, Shape, Theme, TouchPhase, pos2, vec2,
};
use egui_kittest::Harness;

const HIGHLIGHT: Color32 = Color32::from_rgb(200, 224, 250);
const ANSWER_LEFT: f32 = 670.0;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    /// A point over the answer, half the time at the start of a line or a cell.
    fn point(&mut self) -> Pos2 {
        const EDGES: [f32; 5] = [692.0, 693.0, 700.0, 783.0, 847.0];
        let x = if self.below(2) == 0 {
            EDGES[self.below(5) as usize]
        } else {
            690.0 + self.below(570) as f32
        };
        pos2(x, 60.0 + self.below(540) as f32)
    }
}

fn button(harness: &Harness<'_, Sample>, pos: Pos2, pressed: bool) {
    harness.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
}

fn scroll(harness: &mut Harness<'_, Sample>, distance: f32) {
    harness.hover_at(pos2(900.0, 300.0));
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, distance),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(12);
}

fn collect(shape: &Shape, text: &mut String) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, text)),
        Shape::Text(shape) => {
            for row in &shape.galley.rows {
                let marks = row.visuals.mesh.vertices.iter();
                let marks = marks.filter(|vertex| vertex.color == HIGHLIGHT);
                let (left, right) = marks.fold((f32::MAX, f32::MIN), |(left, right), vertex| {
                    (left.min(vertex.pos.x), right.max(vertex.pos.x))
                });
                let chosen = row.glyphs.iter().filter(|glyph| {
                    let middle = glyph.pos.x + glyph.advance_width / 2.0;
                    left < middle && middle < right
                });
                text.extend(chosen.map(|glyph| glyph.chr));
            }
        }
        _ => {}
    }
}

fn highlighted(harness: &Harness<'_, Sample>) -> String {
    let mut text = String::new();
    for clipped in &harness.output().shapes {
        if clipped.clip_rect.left() >= ANSWER_LEFT {
            collect(&clipped.shape, &mut text);
        }
    }
    text
}

fn copied(harness: &mut Harness<'_, Sample>) -> String {
    harness.event(Event::Copy);
    harness.step();
    let commands = &harness.output().platform_output.commands;
    let texts = commands.iter().find_map(|command| match command {
        OutputCommand::CopyText(text) => Some(text.clone()),
        _ => None,
    });
    texts.unwrap_or_default()
}

fn bare(text: &str) -> String {
    text.chars().filter(|char| !char.is_whitespace()).collect()
}

#[test]
fn a_copy_holds_what_is_highlighted() {
    const ROUNDS: usize = 60;
    let mut random = Random(0x9E37_79B9);
    let mut harness = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .with_step_dt(0.016)
        .with_theme(Theme::Light)
        .allow_missing_glyphs()
        .build_eframe(|creation| {
            Sample::new(
                &creation.egui_ctx,
                Options {
                    screen: Screen::Main,
                    theme: Some(Theme::Light),
                    blink: false,
                    system_fonts_only: false,
                    locale: None,
                    hold: None,
                    earlier: 0,
                    split: false,
                    skip: false,
                    measure: None,
                },
            )
        });
    harness.run();
    let mut copies = 0;
    for round in 0..ROUNDS {
        let (from, to) = (random.point(), random.point());
        harness.hover_at(from);
        harness.step();
        button(&harness, from, true);
        harness.step();
        for part in [0.25, 0.5, 0.75, 1.0] {
            harness.hover_at(from + (to - from) * part);
            harness.step();
        }
        button(&harness, to, false);
        harness.run_steps(2);
        if random.below(3) == 0 {
            let distance = if random.below(2) == 0 { 900.0 } else { -900.0 };
            scroll(&mut harness, distance);
        }
        let expected = bare(&highlighted(&harness));
        let text = bare(&copied(&mut harness));
        assert_eq!(text, expected, "round {round}, from {from:?} to {to:?}");
        copies += usize::from(!text.is_empty());
    }
    assert!(copies > ROUNDS / 2, "only {copies} drags selected anything");
}
