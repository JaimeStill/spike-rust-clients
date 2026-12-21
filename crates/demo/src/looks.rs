//! The settings reach the screen: a palette, a space, or a text size chosen in `mikoshi-state`
//! changes what the next frame draws, and a person's damaged palette is told of while the default
//! stands in. Each is read from what the backend drew, not from the theme.

use crate::client::{Client, Options, shipped};
use mikoshi_state::command::Command;
use mikoshi_state::settings::{SetName, Setting, Settings, TextSize};
use native_components::Themes;
use native_components::tokens::{Catalog, Choice, Neutral, Scheme, Source};
use native_toolkit::Color;
use native_toolkit::contract::{Driver, Ink, Watched};
use std::path::PathBuf;

on_each_backend!(
    a_chosen_palette_space_or_text_size_shows_in_the_next_frame,
    a_damaged_palette_of_a_person_s_is_told_of_and_the_default_stands_in,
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

fn choose<D: Driver<Client>>(window: &mut D, setting: Setting) {
    let state = &mut window.app_mut().app.state;
    assert_eq!(state.run(Command::Set(setting)), Ok(()));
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
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-themes")
        .join(std::any::type_name::<D>().replace([':', '<', '>', ' ', ','], "_"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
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
    let state = &mut window.app_mut().app.state;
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
