//! Heights that were measured for another width, text size, scale, or theme are never shown.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading;
use crate::reading::{
    ANSWER, Transcript, Window, change, fingers, frames, open, painted, transcript, usual,
};
use native_egui::testing::Contract;
use native_markdown::Speaker;
use native_toolkit::contract::{Driver, Mark, STEPS};
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{Point, Rect, Wheel};
use std::time::Duration;

on_each_backend!(
    a_change_of_theme_measures_nothing_anew_and_colors_everything,
    the_line_at_the_top_stays_while_all_above_it_is_measured,
    a_view_at_the_end_follows_and_one_above_it_stays,
    fingers_move_it_at_once_and_a_wheel_in_a_few_frames,
);

fn written() -> Transcript {
    let mut transcript = reading::transcript();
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
    size: (f32, f32),
    text: f32,
    scale: f32,
    dark: bool,
}

const LOOK: Look = Look {
    size: (820.0, 500.0),
    text: 15.0,
    scale: 1.0,
    dark: false,
};

/// Changes everything but the scale, which is the system's.
fn wear(reading: &mut impl Driver<Window>, look: Look) {
    change(reading).theme = usual(look.dark).with_text(look.text);
    reading.resize(look.size);
}

fn lines(reading: &impl Driver<Window>) -> Vec<(String, Rect)> {
    let lines = painted(reading).lines.into_iter();
    lines.map(|line| (line.words(), line.rect)).collect()
}

fn same(a: &[(String, Rect)], b: &[(String, Rect)], what: &str) {
    assert!(!a.is_empty());
    assert_eq!(a.len(), b.len(), "{what}");
    for (a, b) in a.iter().zip(b) {
        assert_eq!(a.0, b.0, "{what}");
        let (one, other) = (a.1, b.1);
        let off = [
            one.left - other.left,
            one.top - other.top,
            one.right - other.right,
            one.bottom - other.bottom,
        ];
        assert!(
            off.iter().all(|off| off.abs() < 0.01),
            "{what}: {a:?} and {b:?}"
        );
    }
}

#[test]
fn the_first_frame_after_a_change_is_exact() {
    let changes = [
        Look {
            size: (390.0, 500.0),
            ..LOOK
        },
        Look {
            size: (700.0, 500.0),
            ..LOOK
        },
        Look { text: 19.0, ..LOOK },
        Look { text: 12.0, ..LOOK },
        Look { scale: 1.5, ..LOOK },
        Look { scale: 2.0, ..LOOK },
        Look { dark: true, ..LOOK },
        Look {
            size: (500.0, 640.0),
            text: 17.0,
            scale: 1.0,
            dark: true,
        },
    ];
    for look in changes {
        let mut reading: Contract<_> = open(LOOK.size, written());
        reading.window.set_pixels_per_point(look.scale);
        wear(&mut reading, look);
        reading.frame();
        let first = lines(&reading);
        frames(&mut reading, 200);
        let settled = lines(&reading);
        let mut fresh: Contract<_> = open(look.size, transcript());
        fresh.window.set_pixels_per_point(look.scale);
        wear(&mut fresh, look);
        fresh.frame();
        change(&mut fresh).transcript = written();
        frames(&mut fresh, 200);
        same(&first, &settled, &format!("{look:?}, later"));
        same(&first, &lines(&fresh), &format!("{look:?}, from the start"));
        // And so is all that was out of view.
        for reading in [&mut reading, &mut fresh] {
            reading.tab(false);
            reading.frame();
        }
        for _ in 0..12 {
            reading.press(Key::PageUp, Modifiers::NONE);
            fresh.press(Key::PageUp, Modifiers::NONE);
            same(
                &lines(&reading),
                &lines(&fresh),
                &format!("{look:?}, further up"),
            );
        }
    }
}

fn a_change_of_theme_measures_nothing_anew_and_colors_everything<D: Driver<Window>>() {
    let mut reading: D = open(LOOK.size, written());
    frames(&mut reading, 200);
    let before = lines(&reading);
    wear(&mut reading, Look { dark: true, ..LOOK });
    reading.frame();
    same(&before, &lines(&reading), "dark");
    let theme = usual(true);
    let ink = [theme.ink, theme.muted, theme.primary.ink];
    for mark in reading.app().marks() {
        if let Mark::Text(text) = mark {
            for color in text.inks() {
                assert!(ink.contains(&color), "{color:?}");
            }
        }
    }
}

fn the_line_at_the_top_stays_while_all_above_it_is_measured<D: Driver<Window>>() {
    let mut reading: D = open(LOOK.size, written());
    frames(&mut reading, 200);
    reading.tab(false);
    reading.frame();
    for _ in 0..20 {
        reading.press(Key::PageUp, Modifiers::NONE);
    }
    frames(&mut reading, 20);
    wear(
        &mut reading,
        Look {
            size: (430.0, 500.0),
            ..LOOK
        },
    );
    reading.frame();
    let first = lines(&reading);
    frames(&mut reading, 200);
    same(&first, &lines(&reading), "later");
}

fn a_view_at_the_end_follows_and_one_above_it_stays<D: Driver<Window>>() {
    let mut reading: D = open(LOOK.size, written());
    let more = "\n\nMore of it, at some length, so that another line is needed for it here.";
    change(&mut reading).transcript.push(59, more);
    reading.frame();
    let last = lines(&reading).pop().unwrap();
    assert!(last.0.ends_with("here.") && last.1.bottom < LOOK.size.1);
    reading.point(Point::new(300.0, 200.0));
    reading.wheel(fingers(300.0));
    frames(&mut reading, 40);
    let before = lines(&reading);
    for _ in 0..20 {
        change(&mut reading).transcript.push(59, more);
        reading.frame();
    }
    let after = lines(&reading);
    let shown = before.len().min(after.len());
    same(&before[..shown], &after[..shown], "above the end");
    reading.wheel(fingers(-9000.0));
    frames(&mut reading, 40);
    change(&mut reading).transcript.push(59, "\n\nThe last.");
    reading.frame();
    assert_eq!(lines(&reading).pop().unwrap().0, "The last.");
}

fn fingers_move_it_at_once_and_a_wheel_in_a_few_frames<D: Driver<Window>>() {
    let mut reading: D = open(LOOK.size, written());
    frames(&mut reading, 200);
    reading.point(Point::new(300.0, 200.0));
    let follow = |reading: &mut D, by: Wheel| {
        let before = lines(reading);
        // A line long enough to be the only one of its words, from the ninth on.
        let followed = before
            .iter()
            .skip(8)
            .find(|line| line.0.len() > 20)
            .unwrap()
            .clone();
        reading.wheel(by);
        let mut moved = Vec::new();
        for _ in 0..60 {
            reading.frame();
            let now = lines(reading);
            let same = |line: &&(String, Rect)| line.0 == followed.0;
            moved.extend(now.iter().find(same).map(|it| it.1.top - followed.1.top));
        }
        moved
    };
    let by = Wheel {
        lines: 0.0,
        points: 90.0,
    };
    let moved = follow(&mut reading, by);
    assert!(moved.iter().all(|it| (it - 90.0).abs() < 1.0), "{moved:?}");
    let by = Wheel {
        lines: 3.0,
        points: 0.0,
    };
    let moved = follow(&mut reading, by);
    assert!(moved[0] > 1.0 && moved[0] < 60.0, "{moved:?}");
    assert!(moved.is_sorted() && moved[59] > 118.0, "{moved:?}");
}

/// A test's window measures [`STEPS`] rows a frame, counted in rows rather than in time (issue 65), so the frames a
/// long transcript takes to rest depend on its rows alone: none is spent where one way, above or below, has no more,
/// whether the view is at the end, where a transcript opens, or at the top. On the headless backend alone, whose frames are
/// the test's own: egui's harness runs frames of its own as it opens.
#[test]
fn each_step_of_a_frame_measures_a_row_until_none_is_left() {
    const ROWS: usize = 20 * STEPS;
    for at_top in [false, true] {
        let mut transcript = reading::transcript();
        for _ in 0..ROWS {
            let message = transcript.add(Speaker::Person);
            transcript.push(message, "A line.");
        }
        let mut reading: native_headless::Window<Window> = open(LOOK.size, transcript);
        if at_top {
            reading.point(Point::new(300.0, 200.0));
            reading.wheel(fingers(1.0e7));
        }
        let mut taken = 0;
        while reading
            .wakes()
            .is_some_and(|time| time < Duration::from_secs(1))
            && taken < 10 * ROWS
        {
            reading.frame();
            taken += 1;
        }
        // Alternating with a way that has none left took about twice as many.
        let rows_a_frame = ROWS / STEPS;
        assert!(
            (rows_a_frame - 2..=rows_a_frame + 2).contains(&taken),
            "{taken} frames for {ROWS} rows, at the top: {at_top}"
        );
    }
}
