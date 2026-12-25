//! The settings reach the screen: a palette, a space, or a text size chosen in `mikoshi-state`
//! changes what the next frame draws, and a person's damaged palette is told of while the default
//! stands in. Each is read from what the backend drew, not from the theme.

use crate::client::{Client, Options, shipped};
use crate::session::Talk;
use mikoshi_state::command::Command;
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::kit::controls::Kind as Does;
use mikoshi_state::settings::Scheme as Chosen;
use mikoshi_state::settings::{self, SetName, Setting, Settings, TextSize};
use native_catalog::Themes;
use native_catalog::{Catalog, Source};
use native_components::tokens::{Choice, Hue, Neutral, Role, Scheme, Step, Token};
use native_toolkit::Color;
use native_toolkit::contract::{Driver, Ink, Watched};
use std::path::PathBuf;

on_each_backend!(
    a_chosen_palette_space_or_text_size_shows_in_the_next_frame,
    a_damaged_palette_of_a_person_s_is_told_of_and_the_default_stands_in,
    the_dark_scheme_and_a_role_s_hue_follow_the_palette,
    a_missing_set_is_told_of_on_the_screen,
    a_set_added_to_the_folder_is_offered_when_the_settings_open,
    what_is_wrong_with_a_folder_is_told_on_the_screen,
    a_row_with_no_glyphs_leaves_its_width_to_what_is_in_it,
);

const SIZE: (f32, f32) = (1280.0, 720.0);

fn open<D: Driver<Client>>(settings: Settings, themes: Themes) -> D {
    let options = Options {
        settings,
        ..Options::default()
    };
    let mut window = D::open(SIZE, Watched::new(Client::new(options, themes, "none")));
    window.rest();
    window
}

/// The color the whole window was filled with first.
fn ground<D: Driver<Client>>(window: &D) -> Option<Color> {
    window.screen().into_iter().find_map(|out| match out.what {
        Ink::Fill(rect, color) if rect.width() >= SIZE.0 && rect.height() >= SIZE.1 => Some(color),
        _ => None,
    })
}

/// The largest letters drawn, and all the letters drawn, in order.
fn letters<D: Driver<Client>>(window: &D) -> (f32, String) {
    let mut largest = 0.0_f32;
    let mut all = String::new();
    for out in window.screen() {
        if let Ink::Letters(letters) = out.what {
            largest = largest.max(letters.size);
            all.extend(letters.all.iter().filter_map(|(letter, _)| *letter));
        }
    }
    (largest, all)
}

/// A neutral of a palette in the light scheme, as the catalog resolves it.
fn neutral(catalog: &Catalog, palette: &str, neutral: Neutral) -> Color {
    let choice = Choice {
        palette,
        ..Choice::default()
    };
    let [r, g, b] = catalog
        .resolve(&choice, Scheme::Light)
        .palette
        .neutral(neutral)
        .channels();
    Color::new(r, g, b)
}

/// A token of a palette in a scheme, as the catalog resolves it.
fn token(catalog: &Catalog, palette: &str, scheme: Scheme, token: Token) -> Color {
    let choice = Choice {
        palette,
        ..Choice::default()
    };
    let [r, g, b] = catalog
        .resolve(&choice, scheme)
        .palette
        .get(token)
        .channels();
    Color::new(r, g, b)
}

/// Every color an edge was drawn in.
fn edges<D: Driver<Client>>(window: &D) -> Vec<Color> {
    let edges = window
        .screen()
        .into_iter()
        .filter_map(|out| match out.what {
            Ink::Edge(_, _, color) => Some(color),
            _ => None,
        });
    edges.collect()
}

/// A folder of a person's sets of the test's own, emptied.
fn folder<D>(test: &str) -> PathBuf {
    let backend = std::any::type_name::<D>().replace([':', '<', '>', ' ', ','], "_");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-themes")
        .join(test)
        .join(backend);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
    folder
}

fn choose<D: Driver<Client>>(window: &mut D, setting: Setting) {
    let state = window.app_mut().app.fixture();
    assert_eq!(
        state.run(Command::Settings(settings::Command::Set(setting))),
        Ok(())
    );
    window.frame();
}

fn a_chosen_palette_space_or_text_size_shows_in_the_next_frame<D: Driver<Client>>() {
    let themes = shipped();
    let catalog = themes.catalog().clone();
    let mut window: D = open(Settings::default(), themes);
    assert_eq!(ground(&window), Some(neutral(&catalog, "zen", Neutral::Bg)));
    for palette in ["catppuccin", "github", "everforest"] {
        choose(&mut window, Setting::Palette(SetName::new(palette)));
        let bg = neutral(&catalog, palette, Neutral::Bg);
        assert_eq!(ground(&window), Some(bg), "{palette}");
    }
    let (usual, _) = letters(&window);
    choose(&mut window, Setting::TextSize(TextSize::Largest));
    let (largest, _) = letters(&window);
    assert!(largest > usual + 4.0, "{usual} to {largest}");
    // Compact space draws the conversation's box closer to the window's edge.
    let edges = |window: &D| -> Vec<f32> {
        let edges = window
            .screen()
            .into_iter()
            .filter_map(|out| match out.what {
                Ink::Edge(rect, ..) if rect.height() > 200.0 => Some(rect.top),
                _ => None,
            });
        edges.collect()
    };
    let regular = edges(&window);
    choose(&mut window, Setting::Space(SetName::new("compact")));
    let compact = edges(&window);
    assert!(
        !regular.is_empty() && regular != compact,
        "{regular:?} {compact:?}"
    );
}

fn a_damaged_palette_of_a_person_s_is_told_of_and_the_default_stands_in<D: Driver<Client>>() {
    let folder = folder::<D>("damaged");
    std::fs::write(folder.join("broken.toml"), "format = 1\n[light\nbg = 1\n")
        .unwrap_or_else(|e| panic!("{e}"));
    let themes = Themes::read(vec![(Source::Person, folder)]).unwrap_or_else(|n| panic!("{n}"));
    let catalog = themes.catalog().clone();
    let broken = Settings::default().with(Setting::Palette(SetName::new("broken")));
    let mut window: D = open(broken, themes);
    assert_eq!(
        ground(&window),
        Some(neutral(&catalog, "default", Neutral::Bg)),
        "the default stands in"
    );
    let state = window.app_mut().app.fixture();
    assert_eq!(
        state.settings().palette,
        SetName::new("broken"),
        "the name is kept"
    );
    assert_eq!(state.run(Command::ToggleNotices), Ok(()));
    window.frame();
    let (_, all) = letters(&window);
    assert!(all.contains("broken.toml:2"), "{all}");
}

fn the_dark_scheme_and_a_role_s_hue_follow_the_palette<D: Driver<Client>>() {
    let themes = shipped();
    let catalog = themes.catalog().clone();
    let mut window: D = open(Settings::default(), themes);
    choose(&mut window, Setting::Scheme(Chosen::Dark));
    let dark_bg = token(&catalog, "zen", Scheme::Dark, Token::Neutral(Neutral::Bg));
    assert_eq!(ground(&window), Some(dark_bg));
    // The focus ring and a focused field's edge are primary's ink, which is blue's in these.
    window.tab(false);
    window.frame();
    for palette in ["github", "catppuccin"] {
        choose(&mut window, Setting::Palette(SetName::new(palette)));
        let choice = Choice {
            palette,
            ..Choice::default()
        };
        let roles = catalog.resolve(&choice, Scheme::Dark).palette.roles();
        assert_eq!(roles.hue(Role::Primary), Hue::Blue);
        let ring = token(
            &catalog,
            palette,
            Scheme::Dark,
            Token::Hue(Hue::Blue, Step::Ink),
        );
        assert!(
            edges(&window).contains(&ring),
            "{palette}: {:?}",
            edges(&window)
        );
    }
}

fn a_missing_set_is_told_of_on_the_screen<D: Driver<Client>>() {
    let gone = Settings::default().with(Setting::Palette(SetName::new("gone")));
    let mut window: D = open(gone, shipped());
    let state = window.app_mut().app.fixture();
    assert_eq!(state.run(Command::ToggleNotices), Ok(()));
    window.frame();
    let (_, all) = letters(&window);
    let all: String = all.split_whitespace().collect();
    assert!(all.contains("gone:nosuchset"), "{all}");
}

fn a_set_added_to_the_folder_is_offered_when_the_settings_open<D: Driver<Client>>() {
    let folder = folder::<D>("added");
    let themes =
        Themes::read(vec![(Source::Person, folder.clone())]).unwrap_or_else(|n| panic!("{n}"));
    let mut window: D = open(Settings::default(), themes);
    let harbor = "format = 1\nextends = \"github\"\n[light]\nbg = \"#e8eef2\"\n";
    std::fs::write(folder.join("harbor.toml"), harbor).unwrap_or_else(|e| panic!("{e}"));
    // As the header's settings button asks for it.
    window.app_mut().app.ask(Command::ShowSettings);
    window.frame();
    let palette = Focus::Dialog(InDialog::Palette);
    let control = window.app().app.state().control(&palette);
    let Some(Does::Choice { options, .. }) = control.map(|it| it.kind) else {
        panic!("the settings show no palette");
    };
    let labels: Vec<_> = options.into_iter().map(|(label, _)| label).collect();
    assert!(
        labels.iter().any(|it| it.starts_with("harbor (yours")),
        "{labels:?}"
    );
    assert_eq!(
        &labels[..4],
        ["zen", "github", "catppuccin", "everforest"],
        "the shipped ones first, in the web client's order"
    );
    let zen = labels
        .iter()
        .filter(|it| it.contains("zen") || it.contains("default"));
    assert_eq!(zen.count(), 1, "zen is offered once: {labels:?}");
    choose(&mut window, Setting::Palette(SetName::new("harbor")));
    assert_eq!(ground(&window), Some(Color::new(0xe8, 0xee, 0xf2)));
}

fn what_is_wrong_with_a_folder_is_told_on_the_screen<D: Driver<Client>>() {
    let folder = folder::<D>("reserved");
    let mine = "format = 1\n[light]\nbg = \"#ff0000\"\n";
    std::fs::write(folder.join("default.toml"), mine).unwrap_or_else(|e| panic!("{e}"));
    let themes = Themes::read(vec![(Source::Person, folder)]).unwrap_or_else(|n| panic!("{n}"));
    let mut window: D = open(Settings::default(), themes);
    let state = window.app_mut().app.fixture();
    assert_eq!(state.run(Command::ToggleNotices), Ok(()));
    window.frame();
    let (_, all) = letters(&window);
    let all: String = all.split_whitespace().collect();
    assert!(all.contains("default.toml:defaultisthebuilt-in"), "{all}");
}

/// A gap was left for glyphs that weren't there, and the button broke over two lines in a phone's width.
fn a_row_with_no_glyphs_leaves_its_width_to_what_is_in_it<D: Driver<Client>>() {
    let high = |width| {
        let options = Options {
            settings: Settings::default().with(Setting::TextSize(TextSize::Largest)),
            talk: Talk::Broken,
            ..Options::default()
        };
        let app = Watched::new(Client::new(options, shipped(), "none"));
        let mut window = D::open((width, 844.0), app);
        window.rest();
        window.told(|heard| {
            let mut all = heard.nodes.values();
            let again = all.find(|it| it.label.as_deref() == Some("Read the session again"));
            let bounds = again.and_then(|it| it.bounds);
            bounds.map_or(f64::NAN, |it| it.bottom - it.top)
        })
    };
    // Each edge is rounded by itself, and a second line is 35 higher.
    let (narrow, wide) = (high(390.0), high(1280.0));
    assert!(narrow <= wide + 1.0, "{narrow} beside {wide}");
}
