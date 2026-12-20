//! Heights that were measured for another width, text size, scale, or theme are never shown.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

mod reading;

use eframe::egui::{Key, Modifiers, Rect, Vec2, pos2, vec2};
use native_components::{Theme, Transcript};
use native_markdown::Speaker;
use reading::{ANSWER, Reading, key, open, painted};

fn written() -> Transcript {
    let mut transcript = Transcript::new("test");
    for _ in 0..30 {
        let message = transcript.add(Speaker::Person);
        transcript.push(message, "How long?\n\nAnd from *when*?");
        let message = transcript.add(Speaker::Answer);
        transcript.push(message, ANSWER);
    }
    transcript
}

#[derive(Clone, Copy, Debug)]
struct Look {
    size: Vec2,
    text: f32,
    scale: f32,
    dark: bool,
}

const LOOK: Look = Look {
    size: vec2(820.0, 500.0),
    text: 15.0,
    scale: 1.0,
    dark: false,
};

fn wear(reading: &mut Reading, look: Look) {
    reading.state_mut().theme = Theme {
        text: look.text,
        ..Theme::new(look.dark)
    };
    reading.set_pixels_per_point(look.scale);
    reading.set_size(look.size);
}

fn lines(reading: &Reading) -> Vec<(String, Rect)> {
    let lines = painted(reading).lines.into_iter();
    lines
        .map(|line| {
            (
                line.letters.iter().map(|(letter, _)| *letter).collect(),
                line.rect,
            )
        })
        .collect()
}

fn same(a: &[(String, Rect)], b: &[(String, Rect)], what: &str) {
    assert!(!a.is_empty());
    assert_eq!(a.len(), b.len(), "{what}");
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.0, b.0, "{what}");
        let off = (a.1.min - b.1.min)
            .length()
            .max((a.1.max - b.1.max).length());
        assert!(off < 0.01, "{what}: {a:?} and {b:?}");
    }
}

#[test]
fn the_first_frame_after_a_change_is_exact() {
    let changes = [
        Look {
            size: vec2(390.0, 500.0),
            ..LOOK
        },
        Look {
            size: vec2(700.0, 500.0),
            ..LOOK
        },
        Look { text: 19.0, ..LOOK },
        Look { text: 12.0, ..LOOK },
        Look { scale: 1.5, ..LOOK },
        Look { scale: 2.0, ..LOOK },
        Look { dark: true, ..LOOK },
        Look {
            size: vec2(500.0, 640.0),
            text: 17.0,
            scale: 1.0,
            dark: true,
        },
    ];
    for look in changes {
        let mut reading = open(LOOK.size, written());
        wear(&mut reading, look);
        reading.step();
        let first = lines(&reading);
        reading.run_steps(200);
        let settled = lines(&reading);
        let mut fresh = open(look.size, Transcript::new("test"));
        wear(&mut fresh, look);
        fresh.step();
        fresh.state_mut().transcript = written();
        fresh.run_steps(200);
        same(&first, &settled, &format!("{look:?}, later"));
        same(&first, &lines(&fresh), &format!("{look:?}, from the start"));
        // And so is all that was out of view.
        key(&mut reading, Key::Tab, Modifiers::NONE);
        key(&mut fresh, Key::Tab, Modifiers::NONE);
        for _ in 0..12 {
            key(&mut reading, Key::PageUp, Modifiers::NONE);
            key(&mut fresh, Key::PageUp, Modifiers::NONE);
            same(
                &lines(&reading),
                &lines(&fresh),
                &format!("{look:?}, further up"),
            );
        }
    }
}

#[test]
fn a_change_of_theme_measures_nothing_anew_and_colors_everything() {
    let mut reading = open(LOOK.size, written());
    reading.run_steps(200);
    let before = lines(&reading);
    wear(&mut reading, Look { dark: true, ..LOOK });
    reading.step();
    same(&before, &lines(&reading), "dark");
    let ink = Theme::new(true).colors;
    for clipped in &reading.output().shapes {
        if let eframe::egui::Shape::Text(text) = &clipped.shape {
            for section in &text.galley.job.sections {
                let color = section.format.color;
                assert!(
                    [ink.text, ink.muted, ink.link].contains(&color),
                    "{color:?}"
                );
            }
        }
    }
}

#[test]
fn the_line_at_the_top_stays_while_all_above_it_is_measured() {
    let mut reading = open(LOOK.size, written());
    reading.run_steps(200);
    key(&mut reading, Key::Tab, Modifiers::NONE);
    for _ in 0..20 {
        key(&mut reading, Key::PageUp, Modifiers::NONE);
    }
    reading.run_steps(20);
    wear(
        &mut reading,
        Look {
            size: vec2(430.0, 500.0),
            ..LOOK
        },
    );
    reading.step();
    let first = lines(&reading);
    reading.run_steps(200);
    same(&first, &lines(&reading), "later");
}

#[test]
fn a_view_at_the_end_follows_and_one_above_it_stays() {
    let mut reading = open(LOOK.size, written());
    let more = "\n\nMore of it, at some length, so that another line is needed for it here.";
    reading.state_mut().transcript.push(59, more);
    reading.step();
    let last = lines(&reading).pop().unwrap();
    assert!(last.0.ends_with("here.") && last.1.bottom() < LOOK.size.y);
    reading::move_to(&reading, pos2(300.0, 200.0));
    reading::wheel(&reading, 300.0);
    reading.run_steps(40);
    let before = lines(&reading);
    for _ in 0..20 {
        reading.state_mut().transcript.push(59, more);
        reading.step();
    }
    let after = lines(&reading);
    let shown = before.len().min(after.len());
    same(&before[..shown], &after[..shown], "above the end");
    reading::wheel(&reading, -9000.0);
    reading.run_steps(40);
    reading.state_mut().transcript.push(59, "\n\nThe last.");
    reading.step();
    assert_eq!(lines(&reading).pop().unwrap().0, "The last.");
}
