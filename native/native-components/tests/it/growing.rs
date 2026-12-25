//! A field that grows with its text, by whole lines.

use crate::reading::usual;
use native_components::{Prompt, Theme, area_height, field};
use native_contract::{Driver, Ink, Watched};
use native_frame::App;
use native_interface::{Control, Key, Kind, Modifiers};
use native_surface::{Backend, Rect, Wheel};
use native_view::{Page, Ui};
use std::collections::BTreeSet;

on_each_backend!(
    a_field_grows_a_whole_line_at_a_time_and_then_scrolls_by_whole_lines,
    a_field_with_nothing_in_it_is_a_line_with_no_bar,
);

const MOST: usize = 4;

/// One field, as high as its text.
struct Draft {
    theme: Theme,
    text: String,
    place: Rect,
}

impl App for Draft {
    type Id = u8;
    type Command = String;

    fn page(&self) -> Page<'_, u8, String> {
        let mut page = Page::default();
        let (submit, urgent) = (String::new(), String::new());
        page.add(1, Control::new("Draft", Kind::Area { submit, urgent }));
        page.write = Some(|_, text| Some(text));
        page
    }

    fn run(&mut self, text: String, _backend: &mut dyn Backend) {
        self.text = text;
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        ui.backend.fill(ui.window(), 0.0, self.theme.bg.base);
        let high = area_height(ui, &self.theme, &self.text, 200.0, MOST as u16);
        self.place = Rect::new(10.0, 10.0, 210.0, 10.0 + high);
        let prompt = Prompt {
            words: "Ask",
            name: None,
            key: None,
            is_centered: false,
        };
        field(ui, &self.theme, &1, self.place, (&self.text, Some(prompt)));
    }
}

fn open<D: Driver<Draft>>(is_large: bool) -> D {
    let draft = Draft {
        theme: usual(false).with_text(if is_large {
            Theme::LARGEST
        } else {
            Theme::TEXT
        }),
        text: String::new(),
        place: Rect::default(),
    };
    let mut window = D::open((300.0, 400.0), Watched::new(draft));
    window.frame();
    window.tab(false);
    settle(&mut window);
    window
}

fn settle<D: Driver<Draft>>(window: &mut D) {
    window.frame();
    window.rest();
}

/// The tops of the lines that show, and how many fills there are but the caret's.
fn seen<D: Driver<Draft>>(window: &D) -> (Vec<i32>, usize) {
    let place = window.app().app.place;
    let mut tops = BTreeSet::new();
    let mut fills = 0;
    for out in window.screen() {
        match &out.what {
            Ink::Letters(some) => {
                let own = some.all.iter().filter(|(letter, _)| *letter == Some('x'));
                let seen = own.filter(|(_, at)| out.clip.contains(*at) && place.contains(*at));
                tops.extend(seen.map(|(_, at)| at.y.round() as i32));
            }
            Ink::Fill(rect, _) if rect.width() >= 4.0 => fills += 1,
            _ => {}
        }
    }
    (tops.into_iter().collect(), fills)
}

fn a_field_grows_a_whole_line_at_a_time_and_then_scrolls_by_whole_lines<D: Driver<Draft>>() {
    for is_large in [false, true] {
        let mut window = open::<D>(is_large);
        let line = window
            .app()
            .app
            .theme
            .words(window.app().app.theme.ink)
            .line;
        let one = window.app().app.place.height();
        window.text("x");
        settle(&mut window);
        let (first, fills) = seen(&window);
        assert_eq!(first.len(), 1, "{first:?}");
        for count in 2..=MOST + 3 {
            let shift = Modifiers {
                shift: true,
                ..Modifiers::NONE
            };
            window.press(Key::Enter, shift);
            settle(&mut window);
            let shown = count.min(MOST);
            let due = one + line * (shown - 1) as f32;
            let place = window.app().app.place;
            // The line is there as soon as it is begun, before it has a letter.
            assert!(
                (place.height() - due).abs() < 0.1,
                "{count}: {place:?} {due}"
            );
            window.text("x");
            settle(&mut window);
            let (tops, now) = seen(&window);
            assert_eq!(tops.len(), shown, "{count} lines show at {tops:?}");
            // Whole lines, at the very places where they stood before it scrolled.
            let stands = |(index, top): (usize, &i32)| {
                let due = first[0] as f32 + line * index as f32;
                (*top as f32 - due).abs() <= 1.0
            };
            assert!(tops.iter().enumerate().all(stands), "{count}: {tops:?}");
            if count <= MOST {
                assert_eq!(now, fills, "a bar beside {count} lines");
            }
        }
        // Up through them, each comes to stand on a whole line too.
        for _ in 0..MOST + 2 {
            window.press(Key::Up, Modifiers::NONE);
            settle(&mut window);
            let (tops, _) = seen(&window);
            assert_eq!(tops.len(), MOST, "{tops:?}");
            assert!((tops[0] - first[0]).abs() <= 1, "{tops:?} {first:?}");
        }
        // The wheel turns it by any distance, and it comes to rest on a whole line, where a backend's field turns.
        let middle = window.app().app.place.center();
        window.point(middle);
        for lines in [0.4, 0.7, 1.2] {
            window.wheel(Wheel {
                points: lines * line,
                ..Wheel::default()
            });
            settle(&mut window);
            let (tops, _) = seen(&window);
            assert!(
                tops.len() == MOST && (tops[0] - first[0]).abs() <= 1,
                "{lines}: {tops:?}"
            );
        }
    }
}

fn a_field_with_nothing_in_it_is_a_line_with_no_bar<D: Driver<Draft>>() {
    for is_large in [false, true] {
        let mut window = open::<D>(is_large);
        let (_, empty) = seen(&window);
        let one = window.app().app.place.height();
        window.text("x");
        settle(&mut window);
        assert_eq!(seen(&window).1, empty, "a bar in an empty field");
        assert!((window.app().app.place.height() - one).abs() < 0.1);
    }
}
