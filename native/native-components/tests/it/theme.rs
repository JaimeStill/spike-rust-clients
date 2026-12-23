//! The theme carries every token as its set resolves it. The keeper of the resolved set, `Themes`, is
//! `native-catalog`'s, and tested there. Contrast is the tokens crate's to check, in `native-tokens`' tests.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_components::Scale;
use native_components::Theme;
use native_components::tokens::{Choice, Hue, Neutral, Role, Scheme, Sets, Step};
use native_toolkit::Color;

fn color(c: native_components::tokens::Color) -> Color {
    let [r, g, b] = c.channels();
    Color::new(r, g, b)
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
fn what_a_search_found_is_seen_and_read_on_a_control_in_each_set() {
    use native_components::tokens::Color as Token;
    let sets = Sets::shipped().unwrap();
    let mut count = 0;
    for palette in sets.names() {
        for scheme in [Scheme::Light, Scheme::Dark] {
            let choice = Choice {
                palette,
                ..Choice::default()
            };
            let theme = Theme::new(&sets.resolve(&choice, scheme), Theme::TEXT, 1280.0);
            // Under the pointer two sets' ink has too little to spare for a mark that is seen, which takes a little of it.
            for (ground, least) in [(theme.bg.control, 4.5), (theme.bg.hover, 3.8)] {
                let [red, green, blue, alpha] = theme.mark.parts();
                let share = f32::from(alpha) / 255.0;
                let under = ground.parts();
                let over = |at: usize, own: u8| {
                    let mixed = f32::from(own) * share + f32::from(under[at]) * (1.0 - share);
                    mixed.round() as u8
                };
                let mixed = Token::rgb(over(0, red), over(1, green), over(2, blue));
                let plain = |it: Color| Token::rgb(it.parts()[0], it.parts()[1], it.parts()[2]);
                let contrast = mixed.contrast(plain(theme.ink));
                assert!(contrast >= least, "{palette} {scheme:?}: {contrast:.2}");
                let apart = mixed.distance(plain(ground));
                assert!(apart >= 0.03, "{palette} {scheme:?}: {apart:.3} apart");
            }
            count += 1;
        }
    }
    assert!(count >= 8);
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
        let mut theme = usual.clone();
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
