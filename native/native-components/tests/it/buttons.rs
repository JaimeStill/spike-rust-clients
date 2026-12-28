//! What a button shows, an icon, words and a key, in every kind of it: what it shows is apart from how it is filled.

use crate::reading::usual;
use native_components::glyph::octicons;
use native_components::{Content, Kind, Theme, button_filling, button_saying, label_size_within};
use native_contract::{Driver, Ink, Mark, WIDTH, Watched, keep_drawn};
use native_frame::App;
use native_interface::Control;
use native_surface::{Backend, Color, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    every_kind_shows_an_icon_words_and_a_key_in_a_row,
    a_button_with_an_icon_keeps_the_contract,
    a_button_that_fills_its_place_has_what_it_says_in_the_middle,
);

const KINDS: [Kind; 6] = [
    Kind::Grave,
    Kind::Primary,
    Kind::Plain,
    Kind::Link,
    Kind::Danger,
    Kind::Notice,
];

const NAME: &str = "Open a copy";

/// A button of each kind that can be used, and then one of each that can't.
struct Rows {
    theme: Theme,
    key: Option<&'static str>,
    /// How wide each is at the most.
    most: f32,
    /// How wide and high each was said to be before it was shown.
    sizes: Vec<(f32, f32)>,
}

impl App for Rows {
    type Id = usize;
    type Command = usize;

    fn page(&self) -> Page<'_, usize, usize> {
        let mut page = Page::default();
        for id in 0..2 * KINDS.len() {
            let mut control = Control::button(NAME, id);
            control.refused = (id >= KINDS.len()).then(|| "It is open".to_owned());
            page.add(id, control);
        }
        page
    }

    fn run(&mut self, _command: usize, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, self.theme.bg.base);
        self.sizes.clear();
        let mut top = 12.0;
        for id in 0..2 * KINDS.len() {
            let content = Content {
                icon: Some(octicons::GEAR),
                key: self.key,
                ..NAME.into()
            };
            let size = label_size_within(ui, &self.theme, content, self.most);
            self.sizes.push(size);
            let (kind, at) = (KINDS[id % KINDS.len()], Point::new(12.0, top));
            let shown = button_saying(ui, &self.theme, kind, (&id, content), self.most, |_, _| at);
            top = shown.bottom + 10.0;
        }
    }
}

/// The ground and the ink of a kind that can be used, where neither the pointer nor the focus is on it.
fn role(theme: &Theme, kind: Kind) -> (Color, Color) {
    match kind {
        Kind::Primary => (theme.primary.solid, theme.primary.on),
        Kind::Plain => (theme.bg.control, theme.ink),
        Kind::Link => (theme.bg.base, theme.primary.ink),
        Kind::Danger => (theme.danger.solid, theme.danger.on),
        Kind::Grave => (theme.bg.control, theme.danger.ink),
        Kind::Notice => (theme.warning.tint, theme.ink),
    }
}

fn every_kind_shows_an_icon_words_and_a_key_in_a_row<D: Driver<Rows>>() {
    let large = usual(false).with_text(Theme::LARGEST);
    for theme in [usual(false), usual(true), large] {
        for key in [None, Some("O")] {
            // Room for all of it, and so little that the words break.
            for (most, is_broken) in [(f32::INFINITY, false), (8.0 * theme.size.m, true)] {
                let (gap, icon) = (theme.space.xs3, theme.size.m);
                let app = Rows {
                    theme: theme.clone(),
                    key,
                    most,
                    sizes: Vec::new(),
                };
                let mut window = D::open((600.0, 1600.0), Watched::new(app));
                window.frame();
                let sizes = window.app().app.sizes.clone();
                let mut top = 12.0;
                for (id, (wide, high)) in sizes.into_iter().enumerate() {
                    let told = format!("{id} with {key:?} in {most}");
                    let place = Rect::sized(Point::new(12.0, top), wide, high);
                    top = place.bottom + 10.0;
                    assert!(wide <= most, "{told} is {wide} wide");
                    let (fill, ink) = match KINDS.get(id) {
                        Some(kind) => role(&theme, *kind),
                        None => (theme.bg.base, theme.faint),
                    };
                    let screen = window.screen();
                    let is_fill = |it: &Ink| *it == Ink::Fill(place, fill);
                    assert!(
                        screen.iter().any(|it| is_fill(&it.what)),
                        "{told}: {place:?}"
                    );
                    // The icon, as wide as the row leaves it, in the ink of the words.
                    let corners = screen.iter().filter_map(|it| match &it.what {
                        Ink::Path(area) => Some(area.triangles.iter()),
                        _ => None,
                    });
                    let corners = corners.flatten().filter(|(_, color)| *color == ink);
                    let corners = corners.flat_map(|(corners, _)| corners);
                    let within = |at: &&Point| at.y > place.top && at.y < place.bottom;
                    let across: Vec<f32> = corners.filter(within).map(|at| at.x).collect();
                    let left = across.iter().copied().fold(f32::INFINITY, f32::min);
                    let right = across.iter().copied().fold(0.0, f32::max);
                    // The words, and then the key, each in the room that it has.
                    let marks = window.app().marks().iter();
                    let texts = marks.filter_map(|it| match it {
                        Mark::Text(text) if within(&&text.rect.center()) => Some(text),
                        _ => None,
                    });
                    let texts: Vec<_> = texts.collect();
                    assert_eq!(texts.len(), 1 + usize::from(key.is_some()), "{told}");
                    assert_eq!(texts[0].lines.len() > 1, is_broken, "{told}");
                    assert_eq!(texts[0].color, Some(ink), "{told}");
                    let mut end = place.left + theme.space.xs;
                    assert!(
                        left >= end - 2.0 && right <= end + icon + 2.0,
                        "{told}: {across:?}"
                    );
                    end += icon;
                    for text in &texts {
                        let apart = text.rect.left - end;
                        assert!(apart >= gap - 1.0, "{told}: {} is {apart} apart", text.text);
                        end = text.rect.right;
                    }
                    assert!(
                        end <= place.right - theme.space.xs + 1.0,
                        "{told}: to {end}"
                    );
                }
            }
        }
    }
}

fn a_button_with_an_icon_keeps_the_contract<D: Driver<Rows>>() {
    keep_drawn::<D, _>(WIDTH, |look| {
        let theme = usual(look.dark);
        Rows {
            theme: if look.large {
                theme.with_text(Theme::LARGEST)
            } else {
                theme
            },
            key: Some("O"),
            most: WIDTH - 24.0,
            sizes: Vec::new(),
        }
    });
}

/// One button in a place that is larger than it needs.
struct Filling(Theme, Rect);

impl App for Filling {
    type Id = usize;
    type Command = usize;

    fn page(&self) -> Page<'_, usize, usize> {
        let mut page = Page::default();
        page.add(0, Control::button(NAME, 0));
        page
    }

    fn run(&mut self, _command: usize, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, usize>) {
        button_filling(ui, &self.0, Kind::Plain, (&0, NAME), self.1);
    }
}

fn a_button_that_fills_its_place_has_what_it_says_in_the_middle<D: Driver<Filling>>() {
    let theme = usual(false);
    let place = Rect::sized(Point::new(12.0, 20.0), 300.0, 60.0);
    let mut window = D::open((400.0, 200.0), Watched::new(Filling(theme.clone(), place)));
    window.frame();
    let fill = Ink::Fill(place, theme.bg.control);
    assert!(window.screen().iter().any(|it| it.what == fill));
    let texts = window.app().marks().iter().filter_map(|it| match it {
        Mark::Text(text) => Some(text.rect.center()),
        _ => None,
    });
    let [at] = texts.collect::<Vec<_>>()[..] else {
        panic!("it says one thing");
    };
    let (off, down) = (at.x - place.center().x, at.y - place.center().y);
    assert!(off.abs() <= 1.0 && down.abs() <= 1.0, "{at:?} in {place:?}");
}
