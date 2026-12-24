//! What a field says of itself while there is nothing in it, and the key at its end.

use crate::reading::usual;
use native_components::{Kind, Prompt, Theme, button, field, field_height};
use native_toolkit::contract::{Driver, Mark, Watched};
use native_toolkit::controls;
use native_toolkit::{App, Backend, Control, Page, Point, Rect, Ui};

on_each_backend!(
    a_prompt_with_no_room_ends_in_an_ellipsis_before_the_key_that_goes_to_its_field,
    what_is_typed_in_a_centered_field_stands_in_its_middle,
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
        let kind = controls::Kind::Field { submit };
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
