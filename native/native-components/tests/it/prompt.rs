//! What a field says of itself while there is nothing in it, and the key at its end.

use crate::reading::usual;
use native_components::{Kind, Prompt, Theme, button, field, field_height};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::Control;
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_each_backend!(
    a_prompt_with_no_room_ends_in_an_ellipsis_before_the_key_that_goes_to_its_field,
    a_prompt_that_is_cut_is_its_field_s_hint_whole_until_something_is_typed,
    what_is_typed_in_a_centered_field_stands_in_its_middle,
    a_field_with_a_prompt_shows_a_name_of_its_own_above_it,
);

const LONG: &str = "Search aaa-the-quarterly-operational-planning-and-assessment-archive";
const PLACE: Rect = Rect::new(10.0, 60.0, 290.0, 100.0);

/// A button, and a field under it with a prompt.
struct Search {
    theme: Theme,
    prompt: &'static str,
    text: String,
    is_centered: bool,
}

impl App for Search {
    type Id = u8;
    type Command = String;

    fn page(&self) -> Page<'_, u8, String> {
        let mut page = Page::default();
        page.add(0, Control::button("Contexts", String::new()));
        let submit = String::new();
        let kind = native_interface::Kind::Field { submit };
        page.add(1, Control::new("Search", kind));
        page.write = Some(|_, text| Some(text));
        page
    }

    fn run(&mut self, text: String, _backend: &mut dyn Backend) {
        self.text = text;
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        ui.backend.fill(ui.window(), 0.0, self.theme.bg.base);
        let at = |_, _| Point::new(10.0, 10.0);
        button(ui, &self.theme, Kind::Plain, &0, at);
        let high = field_height(&self.theme, 1, false);
        let bottom = PLACE.top + high;
        let prompt = Prompt {
            words: self.prompt,
            name: None,
            key: Some("/"),
            is_centered: self.is_centered,
        };
        let shown = (self.text.as_str(), Some(prompt));
        field(ui, &self.theme, &1, Rect { bottom, ..PLACE }, shown);
    }
}

/// The prompt as it is painted, with its left and right, and the key's left.
fn painted<D: Driver<Search>>(window: &D) -> (Option<(String, f32, f32)>, Option<f32>) {
    let texts = |is_it: fn(&str) -> bool| {
        let mut marks = window.app().marks().iter();
        marks.find_map(|mark| match mark {
            Mark::Text(it) if is_it(&it.text) => {
                Some((it.text.clone(), it.rect.left, it.rect.right))
            }
            _ => None,
        })
    };
    let key = texts(|it| it == "/").map(|it| it.1);
    (texts(|it| it.starts_with("Search")), key)
}

fn a_prompt_with_no_room_ends_in_an_ellipsis_before_the_key_that_goes_to_its_field<
    D: Driver<Search>,
>() {
    let open = |prompt| {
        let theme = usual(false);
        let text = String::new();
        let search = Search {
            theme,
            prompt,
            text,
            is_centered: false,
        };
        let mut window = D::open((300.0, 200.0), Watched::new(search));
        window.frame();
        window
    };
    let Some((words, ..)) = painted(&open("Search all")).0 else {
        panic!("no prompt");
    };
    assert_eq!(words, "Search all");
    let mut window = open(LONG);
    let (Some((words, _, right)), Some(key)) = painted(&window) else {
        panic!("no prompt, or no key");
    };
    let start = words.strip_suffix('\u{2026}');
    assert!(start.is_some_and(|it| LONG.starts_with(it)), "{words}");
    assert!(right <= key, "{right} {key}");
    // With the keyboard in the field the key is gone, and the prompt has its room.
    window.tab(false);
    window.frame();
    let (focused, no_key) = painted(&window);
    let focused = focused.map_or_else(|| panic!("no prompt"), |it| it.0);
    assert_eq!(no_key, None);
    assert!(focused.ends_with('\u{2026}'), "{focused}");
    assert!(focused.len() > words.len(), "{focused} {words}");
    window.text("a");
    window.frame();
    window.rest();
    assert_eq!(painted(&window), (None, None), "with something in it");
}

fn a_prompt_that_is_cut_is_its_field_s_hint_whole_until_something_is_typed<D: Driver<Search>>() {
    // Whether the prompt shows as a hint, breaks and all.
    let is_told = |window: &D, prompt: &str| {
        let mut marks = window.app().marks().iter();
        marks.any(|mark| match mark {
            Mark::Text(it) => it.rect.top > PLACE.top + 30.0 && it.text == prompt,
            _ => false,
        })
    };
    for (prompt, is_cut) in [("Search all", false), (LONG, true)] {
        for by_key in [true, false] {
            let search = Search {
                theme: usual(false),
                prompt,
                text: String::new(),
                is_centered: false,
            };
            let mut window = D::open((300.0, 200.0), Watched::new(search));
            window.frame();
            if by_key {
                window.tab(false);
            } else {
                window.point(Point::new(60.0, PLACE.top + 10.0));
            }
            for _ in 0..60 {
                window.frame();
            }
            assert_eq!(is_told(&window, prompt), is_cut, "{prompt} {by_key}");
            if by_key {
                window.text("a");
                window.frame();
                window.rest();
                assert!(!is_told(&window, prompt), "with something in it");
            }
        }
    }
}

fn what_is_typed_in_a_centered_field_stands_in_its_middle<D: Driver<Search>>() {
    // A press in the middle of the field puts the caret in the middle of its letters, or after all of them where they
    // stand at its start.
    for (is_centered, expected) in [(true, "88x88"), (false, "8888x")] {
        let search = Search {
            theme: usual(false),
            prompt: "",
            text: "8888".to_owned(),
            is_centered,
        };
        let mut window = D::open((300.0, 200.0), Watched::new(search));
        window.frame();
        let high = field_height(&window.app().app.theme, 1, false);
        window.click(Point::new(PLACE.center().x, PLACE.top + high / 2.0));
        window.frame();
        window.text("x");
        window.frame();
        window.rest();
        assert_eq!(window.app().app.text, expected);
    }
}

/// A field whose name for a tool says more than the one that shows over it.
struct Named(Theme);

impl App for Named {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        let kind = native_interface::Kind::Field { submit: () };
        page.add(0, Control::new("Analysis name for answer 1", kind));
        page
    }

    fn run(&mut self, (): (), _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let bottom = PLACE.top + field_height(&self.0, 1, true);
        let prompt = Prompt {
            words: "answer-1.md",
            name: Some("Analysis name"),
            key: None,
            is_centered: false,
        };
        field(
            ui,
            &self.0,
            &0,
            Rect { bottom, ..PLACE },
            ("", Some(prompt)),
        );
    }
}

fn a_field_with_a_prompt_shows_a_name_of_its_own_above_it<D: Driver<Named>>() {
    let mut window = D::open((300.0, 200.0), Watched::new(Named(usual(false))));
    window.frame();
    let marks = window.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(it) => Some((it.text.as_str(), it.rect)),
        _ => None,
    });
    let texts: Vec<_> = texts.collect();
    let [(name, over), (prompt, inside)] = texts[..] else {
        panic!("{texts:?}");
    };
    assert_eq!((name, prompt), ("Analysis name", "answer-1.md"));
    assert!(over.top >= PLACE.top && over.bottom <= inside.top);
}
