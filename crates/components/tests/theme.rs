//! The theme carries every token as its set resolves it, and the keeper makes it again only when
//! what is wanted changes. Contrast is the tokens crate's to check, in `native-tokens`' tests.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::path::PathBuf;

use native_components::Scale;
use native_components::tokens::{Choice, Hue, Neutral, Role, Scheme, Sets, Source, Step};
use native_components::{Look, Theme, Themes, Wanted};
use native_toolkit::Color;

fn color(c: native_components::tokens::Color) -> Color {
    let [r, g, b] = c.channels();
    Color::new(r, g, b)
}

fn wanted(palette: &str, scheme: Scheme) -> Wanted {
    Wanted {
        palette: palette.to_owned(),
        space: "default".to_owned(),
        letters: "default".to_owned(),
        scheme,
        text: Theme::TEXT,
    }
}

#[test]
fn a_theme_carries_each_color_as_its_set_resolves_it() {
    let sets = Sets::shipped().unwrap();
    for palette in ["zen", "everforest", "github", "catppuccin"] {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let choice = Choice {
                palette,
                ..Choice::default()
            };
            let resolved = sets.resolve(&choice, scheme);
            let p = &resolved.palette;
            let theme = Theme::new(&resolved, Theme::TEXT, 1280.0);
            let told = format!("{palette} {scheme:?}");
            assert_eq!(theme.dark, scheme == Scheme::Dark, "{told}");
            assert_eq!(theme.bg.base, color(p.neutral(Neutral::Bg)), "{told}");
            assert_eq!(theme.bg.hover, color(p.neutral(Neutral::Hover)), "{told}");
            assert_eq!(theme.ink, color(p.neutral(Neutral::Ink)), "{told}");
            assert_eq!(theme.outline, color(p.neutral(Neutral::Outline)), "{told}");
            assert_eq!(
                theme.primary.on,
                color(p.role(Role::Primary, Step::On)),
                "{told}"
            );
            assert_eq!(
                theme.danger.ink,
                color(p.role(Role::Danger, Step::Ink)),
                "{told}"
            );
            let yellow = theme.hue(Hue::Yellow);
            assert_eq!(yellow.tint, color(p.hue(Hue::Yellow, Step::Tint)), "{told}");
            assert_eq!(
                yellow.ink_large,
                color(p.hue(Hue::Yellow, Step::InkLarge)),
                "{told}"
            );
        }
    }
}

#[test]
fn spaces_and_sizes_follow_the_text_the_set_and_the_width() {
    let sets = Sets::shipped().unwrap();
    let regular = sets.resolve(&Choice::default(), Scheme::Light);
    let compact = Choice {
        space: "compact",
        ..Choice::default()
    };
    let compact = sets.resolve(&compact, Scheme::Light);
    let wide = Theme::new(&regular, 15.0, 1280.0);
    // web-foundation's regular base: 1.125 em at 1280 px, 1 em at 360.
    assert!((wide.space.s - 15.0 * 1.125).abs() < 1e-4);
    assert!((wide.space.xs3 - wide.space.s / 4.0).abs() < 1e-4);
    assert!((wide.with_width(360.0).space.s - 15.0).abs() < 1e-4);
    assert!((wide.with_text(20.0).space.s - 20.0 * 1.125).abs() < 1e-4);
    assert!((wide.with_text(20.0).size.m - 20.0).abs() < 1e-4);
    assert!((wide.size.l - 15.0 * 1.2).abs() < 1e-4);
    let small = Theme::new(&compact, 15.0, 1280.0);
    assert!((small.space.s - 15.0 * 0.875).abs() < 1e-4);
    assert!(small.radius.m < wide.radius.m);
    // A list's scale follows the spaces, so that its rows are measured again.
    assert!(small.look(500.0).scale < wide.look(500.0).scale);
    assert!((wide.look(500.0).scale - 1.0).abs() < 1e-4);
}

#[test]
fn every_color_a_theme_paints_changes_what_a_list_keeps() {
    let sets = Sets::shipped().unwrap();
    let usual = Theme::new(
        &sets.resolve(&Choice::default(), Scheme::Dark),
        15.0,
        1280.0,
    );
    let odd = Color::new(1, 2, 3);
    let mut changes: Vec<(String, Theme)> = Vec::new();
    let mut change = |name: &str, set: &dyn Fn(&mut Theme)| {
        let mut theme = usual;
        set(&mut theme);
        changes.push((name.to_owned(), theme));
    };
    change("bg.base", &|t| t.bg.base = odd);
    change("bg.raised", &|t| t.bg.raised = odd);
    change("bg.control", &|t| t.bg.control = odd);
    change("bg.hover", &|t| t.bg.hover = odd);
    change("bg.scrim", &|t| t.bg.scrim = odd);
    change("rule", &|t| t.rule = odd);
    change("outline", &|t| t.outline = odd);
    change("ink", &|t| t.ink = odd);
    change("muted", &|t| t.muted = odd);
    change("faint", &|t| t.faint = odd);
    type RoleOf = fn(&mut Theme) -> &mut Scale;
    type StepOf = fn(&mut Scale) -> &mut Color;
    let roles: [(&str, RoleOf); 5] = [
        ("primary", |t| &mut t.primary),
        ("accent", |t| &mut t.accent),
        ("success", |t| &mut t.success),
        ("warning", |t| &mut t.warning),
        ("danger", |t| &mut t.danger),
    ];
    let steps: [(&str, StepOf); 6] = [
        ("tint", |s| &mut s.tint),
        ("stroke", |s| &mut s.stroke),
        ("solid", |s| &mut s.solid),
        ("ink", |s| &mut s.ink),
        ("ink.large", |s| &mut s.ink_large),
        ("on", |s| &mut s.on),
    ];
    for (role, scale) in roles {
        for (step, at) in steps {
            change(&format!("{role}.{step}"), &|t| *at(scale(t)) = odd);
        }
    }
    for hue in 0..8 {
        for (step, at) in steps {
            change(&format!("hue {hue}.{step}"), &|t| {
                *at(&mut t.hues[hue]) = odd
            });
        }
    }
    let paint = usual.look(500.0).paint;
    for (name, theme) in changes {
        assert_ne!(theme.look(500.0).paint, paint, "{name}");
    }
}

#[test]
fn a_missing_set_is_told_of_once_and_the_default_stands_in() {
    let mut themes = Themes::read(Vec::new()).unwrap();
    themes.choose(&wanted("default", Scheme::Light));
    let usual = themes.theme(&wanted("default", Scheme::Light), 1280.0);
    assert_eq!(themes.events(), [Look(None)]);
    // The Query alone raises nothing, though the choice it is asked of wasn't chosen.
    let gone = themes.theme(&wanted("gone", Scheme::Light), 1280.0);
    assert_eq!(themes.events(), []);
    themes.choose(&wanted("gone", Scheme::Light));
    let theme = themes.theme(&wanted("gone", Scheme::Light), 1280.0);
    assert_eq!(theme, gone);
    assert_eq!(theme, usual);
    let events = themes.events();
    let [Look(Some(told))] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert!(told.starts_with("gone: no such set"), "{told}");
    // A Query: asked again, at another width or not, it answers the same and raises nothing; choosing the same
    // again raises nothing either.
    assert_eq!(themes.theme(&wanted("gone", Scheme::Light), 1280.0), theme);
    let _ = themes.theme(&wanted("gone", Scheme::Light), 900.0);
    themes.choose(&wanted("gone", Scheme::Light));
    assert_eq!(themes.events(), []);
    // Read again, the same sets are as wrong as before: nothing new to tell, so a dismissal holds.
    themes.read_again();
    assert_eq!(themes.theme(&wanted("gone", Scheme::Light), 1280.0), theme);
    assert_eq!(themes.events(), []);
    themes.choose(&wanted("default", Scheme::Light));
    assert_eq!(themes.events(), [Look(None)]);
}

#[test]
fn a_file_added_to_the_folder_shows_once_it_is_read_again() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("themes-added");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let mut themes = Themes::read(vec![(Source::Person, folder.clone())]).unwrap();
    themes.choose(&wanted("mine", Scheme::Dark));
    let before = themes.theme(&wanted("mine", Scheme::Dark), 1280.0);
    let events = themes.events();
    assert!(matches!(events.as_slice(), [Look(Some(_))]), "{events:?}");
    fs::write(
        folder.join("mine.toml"),
        "format = 1\nextends = \"github\"\n[dark]\nbg = \"#000000\"\n",
    )
    .unwrap();
    assert!(themes.catalog().get("mine").is_none());
    // The read raises the Event, before anything asks for the theme.
    themes.read_again();
    // Github's dark scheme fails the check in three places, which mine keeps, so the notice now counts them.
    assert_eq!(
        themes.events(),
        [Look(Some(
            "mine has 3 warnings, listed in Settings.".to_owned()
        ))],
        "read again with other notices"
    );
    let listed = themes.catalog().get("mine").unwrap();
    assert_eq!(listed.source, Source::Person);
    let after = themes.theme(&wanted("mine", Scheme::Dark), 1280.0);
    assert_ne!(after, before);
    assert_eq!(after.bg.base, Color::new(0, 0, 0));
}
