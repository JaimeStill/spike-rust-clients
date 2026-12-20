//! What only egui does beneath the toolkit. What every backend does is in the toolkit's contract.

use egui::{Color32, Shape, Theme, ViewportId};
use native_egui::testing::{Window, open};
use native_toolkit::{App, Backend, Color, Page, Rect, Ui};
use std::time::Duration;

/// A background with a box on it, and a time after which it wants to be shown again.
struct Sheet {
    background: Color,
    over: Color,
    wake: Option<Duration>,
}

impl App for Sheet {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) -> Vec<()> {
        let window = ui.window();
        ui.backend.fill(window, 0.0, self.background);
        ui.backend.fill(window, 0.0, self.over);
        ui.backend.fill(
            Rect::new(0.0, 0.0, 9.0, 9.0),
            0.0,
            Color::new(255, 255, 255),
        );
        if let Some(time) = self.wake {
            ui.backend.wake_after(time);
        }
        Vec::new()
    }
}

fn shown(background: Color, over: Color, wake: Option<Duration>) -> Window<Sheet> {
    let page = Sheet {
        background,
        over,
        wake,
    };
    let mut window = open((200.0, 100.0), page);
    window.run_steps(3);
    window
}

const DARK: Color = Color::new(20, 20, 24);
const HALF: Color = Color(255, 255, 255, 128);

#[test]
fn letters_are_blended_for_the_background_whatever_lies_over_it() {
    for (background, theme) in [
        (DARK, Theme::Dark),
        (Color::new(250, 250, 250), Theme::Light),
    ] {
        let window = shown(background, Color(128, 128, 128, 100), None);
        assert_eq!(window.ctx.theme(), theme);
    }
}

#[test]
fn a_color_covers_as_much_as_it_says() {
    let window = shown(DARK, HALF, None);
    let mut shapes = window.output().shapes.iter();
    let half = Color32::from_rgba_unmultiplied(255, 255, 255, 128);
    assert!(shapes.any(|it| matches!(&it.shape, Shape::Rect(rect) if rect.fill == half)));
}

#[test]
fn it_wakes_after_the_time_it_is_asked_to() {
    for (wake, least, most) in [
        (None, Duration::MAX, Duration::MAX),
        (
            Some(Duration::from_secs(2)),
            Duration::from_secs(1),
            Duration::from_secs(2),
        ),
        (Some(Duration::ZERO), Duration::ZERO, Duration::ZERO),
    ] {
        let window = shown(DARK, HALF, wake);
        let delay = window.output().viewport_output[&ViewportId::ROOT].repaint_delay;
        assert!((least..=most).contains(&delay), "{wake:?}: {delay:?}");
    }
}
