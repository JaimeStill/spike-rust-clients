//! Words in a few lines, of which the last ends in an ellipsis where they aren't all there.

use crate::reading::usual;
use native_components::{Theme, in_lines};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_surface::{Backend, Point};
use native_view::{Page, Ui};

on_each_backend!(words_are_cut_between_two_letters_however_long_each_is);

/// Words in two lines this wide.
struct Said {
    theme: Theme,
    words: String,
    width: f32,
}

impl App for Said {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        Page::default()
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let style = self.theme.reading(self.theme.ink);
        let (laid, is_whole) = in_lines(ui, &self.words, (style, self.width), 2);
        assert!(laid.lines().len() <= 2, "{}", self.width);
        assert_eq!(is_whole, !laid.job.text.ends_with('\u{2026}'));
        ui.backend.text(Point::new(10.0, 10.0), &laid, None);
    }
}

/// A letter is all that a person sees as one: here one with many accents, a family drawn as one, and a syllable of so many
/// consonants that it is wider than some of the lines.
fn words_are_cut_between_two_letters_however_long_each_is<D: Driver<Said>>() {
    let accents = format!("o{}", "\u{301}".repeat(12));
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}".to_owned();
    let syllable = format!("{}\u{1161}", "\u{1100}".repeat(7));
    for letter in [accents, family, syllable] {
        let mut cuts = 0;
        for width in 4..90_u8 {
            let app = Said {
                theme: usual(false),
                words: letter.repeat(20),
                width: f32::from(width),
            };
            let window = D::open((300.0, 200.0), Watched::new(app));
            let mut marks = window.app().marks().iter();
            let shown = marks.find_map(|it| match it {
                Mark::Text(it) => it.text.strip_suffix('\u{2026}'),
                _ => None,
            });
            // One that has room for all of them cuts none.
            let Some(shown) = shown else {
                continue;
            };
            assert_eq!(shown.len() % letter.len(), 0, "{width}: {shown:?}");
            cuts += usize::from(!shown.is_empty());
        }
        assert!(cuts > 10, "{letter}: {cuts}");
    }
}
