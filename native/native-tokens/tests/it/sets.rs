//! Reading sets: the shipped ones, a person's, and every way one can be missing or damaged. A set
//! never fails the program: the default stands in, and the notice names the file and line.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_tokens::{
    Character, Choice, Color, Fault, Hue, MAX_BYTES, Neutral, Notice, Problem, Resolved, Role,
    Roles, Scheme, Sets, Stated, StatedHue, Step, Token,
};

fn shipped() -> Sets {
    Sets::shipped().unwrap()
}

fn palette(sets: &Sets, name: &str, scheme: Scheme) -> Resolved {
    let choice = Choice {
        palette: name,
        ..Choice::default()
    };
    sets.resolve(&choice, scheme)
}

fn with(name: &str, text: &str) -> Sets {
    let mut sets = shipped();
    sets.insert(name, &format!("{name}.toml"), text.as_bytes());
    sets
}

fn hex(text: &str) -> Color {
    Color::parse_hex(text).unwrap()
}

fn only(notices: &[Notice]) -> &Notice {
    assert_eq!(notices.len(), 1, "{notices:#?}");
    &notices[0]
}

const BOTH: [Scheme; 2] = [Scheme::Light, Scheme::Dark];
const PALETTES: [&str; 5] = ["default", "zen", "everforest", "github", "catppuccin"];

#[test]
fn every_shipped_set_reads_without_a_notice() {
    let sets = shipped();
    let names: Vec<&str> = sets.names().collect();
    assert_eq!(
        names,
        [
            "catppuccin",
            "compact",
            "default",
            "everforest",
            "github",
            "sans",
            "zen"
        ]
    );
    for name in names {
        assert_eq!(sets.notices(name), [], "{name}");
    }
}

#[test]
fn every_shipped_palette_reads_at_every_pair_and_keeps_every_tone_in_its_band() {
    // Where contrast and the theme's range can't both hold, contrast wins, and the check names
    // the tone; near hues are a backstop warning. Neither is a failure of the shipped files.
    let sets = shipped();
    for name in PALETTES {
        for scheme in BOTH {
            let resolved = palette(&sets, name, scheme);
            for f in &resolved.findings {
                let warned = matches!(
                    f.fault,
                    Fault::Lightness { .. } | Fault::Chroma { .. } | Fault::Near { .. }
                );
                assert!(warned, "{name} {scheme:?}: {f:?}");
            }
        }
    }
}

#[test]
fn a_person_s_hue_outside_its_name_s_band_or_the_theme_s_range_is_named() {
    // In Zen's light range, which it states, since a set that restates a solid and no range
    // has one measured from its own solids: a yellow that is really a green, and a pale, greyed blue.
    let sets = with(
        "off",
        "format = 1\nextends = \"zen\"\n[light]\n\
         range = { lightness = [0.4497, 0.6153], chroma = [0.0619, 0.1676] }\n\
         yellow = \"#3a7a3a\"\nblue = \"#b0b8c8\"\n",
    );
    let r = palette(&sets, "off", Scheme::Light);
    let faults = |hue: Hue| -> Vec<Fault> {
        let token = Token::Hue(hue, Step::Solid);
        r.findings
            .iter()
            .filter(|f| f.token == token)
            .map(|f| f.fault)
            .collect()
    };
    let yellow = faults(Hue::Yellow);
    let band = native_tokens::band(Hue::Yellow);
    assert!(
        yellow.contains(&Fault::Band {
            angle: angle_of("#3a7a3a"),
            band
        }),
        "{yellow:?}"
    );
    let blue = faults(Hue::Blue);
    let range = r.palette.range();
    let lightness =
        |f: &Fault| matches!(f, Fault::Lightness { range: x, .. } if *x == range.lightness);
    assert!(blue.iter().any(lightness), "{blue:?}");
    assert!(
        blue.iter().any(|f| matches!(f, Fault::Chroma { .. })),
        "{blue:?}"
    );
}

/// A color's OKLCH hue angle, in degrees.
fn angle_of(text: &str) -> f64 {
    let [_, a, b] = hex(text).oklab();
    b.atan2(a).to_degrees().rem_euclid(360.0)
}

#[test]
fn a_range_is_kept_as_stated_and_measured_from_the_solids_only_where_none_is() {
    let sets = with(
        "own",
        "format = 1\n[dark]\nrange = { lightness = [0.1, 0.9], chroma = [0.0, 0.4] }\n",
    );
    let stated = Character {
        lightness: [0.1, 0.9],
        chroma: [0.0, 0.4],
    };
    let r = palette(&sets, "own", Scheme::Dark);
    assert_eq!((r.palette.range(), r.notices), (stated, vec![]));
    // Every chain ends at the default, which states a range, so the loader always has one;
    // resolve, which the web may call directly, measures one where a Stated has none.
    let mut bare = stated_of(&default_palette(Scheme::Dark));
    bare.range = None;
    let solids = bare.hues.map(|h| h.solid);
    let resolved = native_tokens::resolve(&bare, Scheme::Dark, Roles::default());
    assert_eq!(resolved.range(), Character::measured(&solids));
}

#[test]
fn a_set_that_restates_a_solid_and_no_range_has_its_range_measured_from_its_solids() {
    let sets = with(
        "warm",
        "format = 1\nextends = \"github\"\n[dark]\nred = \"#ff2040\"\n",
    );
    let r = palette(&sets, "warm", Scheme::Dark);
    // Red is first of Hue::ALL.
    let mut solids = stated_of(&palette(&sets, "github", Scheme::Dark).palette)
        .hues
        .map(|h| h.solid);
    solids[0] = hex("#ff2040");
    assert_eq!(r.palette.range(), Character::measured(&solids));
    // A set that restates no solid keeps the range of the set it extends.
    let roles = with(
        "roles",
        "format = 1\nextends = \"github\"\nroles = { accent = \"purple\" }\n",
    );
    assert_eq!(
        palette(&roles, "roles", Scheme::Dark).palette.range(),
        palette(&roles, "github", Scheme::Dark).palette.range()
    );
}

#[test]
fn a_range_that_is_not_two_ordered_pairs_is_ignored_with_its_line() {
    for range in [
        "[0.1, 0.9]",
        "{ lightness = [0.9, 0.1], chroma = [0.0, 0.4] }",
        "{ lightness = [0.1, 0.9] }",
        "{ lightness = [0.1, 0.9], chroma = [0.0, 0.4], hue = [0, 1] }",
        "{ lightness = [0.1, 0.9], chroma = [-0.1, 0.4] }",
    ] {
        let sets = with("own", &format!("format = 1\n[dark]\nrange = {range}\n"));
        let r = palette(&sets, "own", Scheme::Dark);
        let notice = only(&r.notices);
        assert_eq!(notice.line, Some(3), "{range}");
        assert!(matches!(&notice.problem, Problem::Invalid { key, .. } if key == "dark.range"));
        assert_eq!(
            r.palette.range(),
            default_palette(Scheme::Dark).range(),
            "{range}"
        );
    }
}

/// A palette's neutrals and solids as stated values, every other step left to be worked out.
fn stated_of(p: &native_tokens::Palette) -> Stated {
    Stated {
        range: Some(p.range()),
        bg: p.neutral(Neutral::Bg),
        raised: p.neutral(Neutral::Raised),
        control: p.neutral(Neutral::Control),
        hover: None,
        rule: p.neutral(Neutral::Rule),
        outline: p.neutral(Neutral::Outline),
        ink: p.neutral(Neutral::Ink),
        muted: p.neutral(Neutral::Muted),
        faint: p.neutral(Neutral::Faint),
        hues: Hue::ALL.map(|h| StatedHue::solid(p.hue(h, Step::Solid))),
    }
}

#[test]
fn zen_is_the_default_palette() {
    let sets = shipped();
    for scheme in BOTH {
        assert_eq!(
            palette(&sets, "zen", scheme).palette,
            palette(&sets, "default", scheme).palette
        );
    }
}

/// A set stating every token of a resolved palette, as a person might copy one.
fn stating_everything(resolved: &Resolved, scheme: &str) -> String {
    let p = &resolved.palette;
    let r = p.range();
    let mut text = format!(
        "format = 1\n\n[{scheme}]\nrange = {{ lightness = {:?}, chroma = {:?} }}\n",
        r.lightness, r.chroma
    );
    for n in Neutral::ALL {
        text += &format!("{} = \"{}\"\n", n.key(), p.neutral(n));
    }
    for h in Hue::ALL {
        let steps: Vec<String> = Step::ALL
            .iter()
            .map(|s| format!("\"{}\" = \"{}\"", s.name(), p.hue(h, *s)))
            .collect();
        text += &format!("{} = {{ {} }}\n", h.name(), steps.join(", "));
    }
    text
}

#[test]
fn resolving_what_was_resolved_changes_nothing() {
    for name in PALETTES {
        for (scheme, word) in [(Scheme::Light, "light"), (Scheme::Dark, "dark")] {
            let first = palette(&shipped(), name, scheme);
            let sets = with("copy", &stating_everything(&first, word));
            let again = palette(&sets, "copy", scheme);
            assert_eq!(again.notices, []);
            assert_eq!(again.palette, first.palette, "{name} {word}");
        }
    }
}

#[test]
fn a_set_states_only_what_differs_and_the_rest_is_worked_out_from_it() {
    let sets = with(
        "zen-warm",
        r##"
format = 1
extends = "zen"
roles = { accent = "purple" }

[light]
red = "#9c2f45"
blue = { solid = "#286486", ink = "#1d4f6b" }
muted = "#555555"

[dark]
red = "#e07383"

[space]
base = [1.0, 1.125]
"##,
    );
    let zen = palette(&sets, "zen", Scheme::Light).palette;
    let warm = palette(&sets, "zen-warm", Scheme::Light);
    assert_eq!(warm.notices, []);
    let p = &warm.palette;
    assert_eq!(p.hue(Hue::Red, Step::Solid), hex("#9c2f45"));
    assert_ne!(p.hue(Hue::Red, Step::Tint), zen.hue(Hue::Red, Step::Tint));
    assert_ne!(p.hue(Hue::Red, Step::Ink), zen.hue(Hue::Red, Step::Ink));
    assert_eq!(p.hue(Hue::Blue, Step::Ink), hex("#1d4f6b"));
    assert_eq!(p.neutral(Neutral::Muted), hex("#555555"));
    assert_eq!(p.neutral(Neutral::Bg), zen.neutral(Neutral::Bg));
    assert_eq!(p.hue(Hue::Green, Step::Ink), zen.hue(Hue::Green, Step::Ink));
    assert_eq!(p.roles().hue(Role::Accent), Hue::Purple);
    assert_eq!(
        p.role(Role::Primary, Step::Ink),
        p.hue(Hue::Blue, Step::Ink)
    );
    let dark = palette(&sets, "zen-warm", Scheme::Dark).palette;
    assert_eq!(dark.hue(Hue::Red, Step::Solid), hex("#e07383"));
}

#[test]
fn each_of_the_three_names_takes_its_own_family_from_its_set() {
    let sets = shipped();
    let choice = Choice {
        palette: "everforest",
        space: "compact",
        letters: "sans",
        roles: &[],
    };
    let r = sets.resolve(&choice, Scheme::Dark);
    let base = sets.resolve(&Choice::default(), Scheme::Dark);
    assert_eq!(r.notices, []);
    assert_eq!(
        r.palette,
        palette(&sets, "everforest", Scheme::Dark).palette
    );
    assert_eq!(r.space.base, [0.75, 0.875]);
    assert_eq!(r.space.radius, 0.25);
    assert_eq!(r.space.thin, base.space.thin);
    assert_eq!(r.letters.ui[0], "system-ui");
    assert_eq!(r.letters.code, base.letters.code);
    assert_eq!(r.letters.strong, 600);
    // A palette's set states no space, so choosing it for space gives the default's.
    let crossed = Choice {
        space: "everforest",
        ..Choice::default()
    };
    assert_eq!(sets.resolve(&crossed, Scheme::Dark).space, base.space);
}

/// The default's palette, which stands in when a set is refused.
fn default_palette(scheme: Scheme) -> native_tokens::Palette {
    palette(&shipped(), "default", scheme).palette
}

#[test]
fn a_newer_major_format_is_refused_and_named_with_its_line() {
    let sets = with(
        "next",
        "# from a newer program\nformat = 2\n[light]\nbg = \"#000000\"\n",
    );
    let r = palette(&sets, "next", Scheme::Light);
    let notice = only(&r.notices);
    assert_eq!(notice.problem, Problem::NewerFormat { format: 2 });
    assert_eq!((notice.file.as_str(), notice.line), ("next.toml", Some(2)));
    assert_eq!(r.palette, default_palette(Scheme::Light));
    assert!(
        notice
            .to_string()
            .starts_with("next.toml:2: format 2 is newer")
    );
}

#[test]
fn a_set_no_source_holds_gives_way_to_the_default() {
    let r = palette(&shipped(), "gone", Scheme::Dark);
    let notice = only(&r.notices);
    assert_eq!(notice.problem, Problem::Missing);
    assert_eq!(notice.file, "gone");
    assert_eq!(r.palette, default_palette(Scheme::Dark));
}

#[test]
fn a_file_that_is_not_toml_is_refused_with_its_line() {
    let sets = with("broken", "format = 1\n\n[light\nbg = \"#000000\"\n");
    let r = palette(&sets, "broken", Scheme::Light);
    let notice = only(&r.notices);
    assert!(
        matches!(notice.problem, Problem::Unreadable { .. }),
        "{notice:?}"
    );
    assert_eq!(notice.line, Some(3));
    assert_eq!(r.palette, default_palette(Scheme::Light));
}

#[test]
fn a_file_over_the_limit_or_not_text_is_refused() {
    let mut sets = shipped();
    let large = format!("format = 1\n#{}\n", "x".repeat(MAX_BYTES));
    sets.insert("large", "large.toml", large.as_bytes());
    sets.insert("binary", "binary.toml", &[0x66, 0xff, 0xfe, 0x00]);
    let r = palette(&sets, "large", Scheme::Light);
    assert_eq!(
        only(&r.notices).problem,
        Problem::TooLarge { bytes: large.len() }
    );
    assert_eq!(r.palette, default_palette(Scheme::Light));
    let r = palette(&sets, "binary", Scheme::Light);
    assert_eq!(only(&r.notices).problem, Problem::NotText);
}

#[test]
fn a_bad_value_costs_itself_alone_and_the_extended_value_stands() {
    let text = "format = 1\nextends = \"github\"\n\n[light]\nbg = \"#ffffff\"\nred = \"crimson\"\n\n[space]\nbase = [1.0]\nradius = 9\n\n[type]\nstrong = \"bold\"\nui = []\n";
    let sets = with("typo", text);
    let github = palette(&sets, "github", Scheme::Light).palette;
    let choice = Choice {
        palette: "typo",
        space: "typo",
        letters: "typo",
        roles: &[],
    };
    let r = sets.resolve(&choice, Scheme::Light);
    let base = sets.resolve(&Choice::default(), Scheme::Light);
    let seen: Vec<(Option<usize>, String)> = r
        .notices
        .iter()
        .map(|n| match &n.problem {
            Problem::Invalid { key, .. } => (n.line, key.clone()),
            other => panic!("{other:?}"),
        })
        .collect();
    let want = [
        (6, "light.red"),
        (9, "space.base"),
        (10, "space.radius"),
        (13, "type.strong"),
        (14, "type.ui"),
    ];
    assert_eq!(seen, want.map(|(l, k)| (Some(l), k.to_owned())));
    assert_eq!(r.palette.neutral(Neutral::Bg), hex("#ffffff"));
    assert_eq!(
        r.palette.hue(Hue::Red, Step::Solid),
        github.hue(Hue::Red, Step::Solid)
    );
    assert_eq!(r.space, base.space);
    assert_eq!(r.letters, base.letters);
    assert_eq!(
        r.notices[0].to_string(),
        "typo.toml:6: light.red: ignored, it must be a color as \"#rrggbb\""
    );
}

#[test]
fn an_unknown_name_is_ignored_with_its_line() {
    let sets = with(
        "odd",
        "format = 1\nflavor = \"mint\"\n[light]\nbg = \"#ffffff\"\nteal = \"#008080\"\nred = { solid = \"#aa0000\", shade = \"#880000\" }\n",
    );
    let r = palette(&sets, "odd", Scheme::Light);
    let seen: Vec<(Option<usize>, Problem)> = r
        .notices
        .iter()
        .map(|n| (n.line, n.problem.clone()))
        .collect();
    let unknown = |key: &str| Problem::UnknownName {
        key: key.to_owned(),
    };
    assert_eq!(
        seen,
        [
            (Some(2), unknown("flavor")),
            (Some(5), unknown("light.teal")),
            (Some(6), unknown("light.red.shade")),
        ]
    );
    assert_eq!(r.palette.neutral(Neutral::Bg), hex("#ffffff"));
    assert_eq!(r.palette.hue(Hue::Red, Step::Solid), hex("#aa0000"));
}

#[test]
fn a_file_without_a_format_is_read_as_format_1_and_says_so() {
    let sets = with("bare", "[light]\nbg = \"#ffffff\"\n");
    let r = palette(&sets, "bare", Scheme::Light);
    assert_eq!(only(&r.notices).problem, Problem::NoFormat);
    assert_eq!(r.palette.neutral(Neutral::Bg), hex("#ffffff"));
}

#[test]
fn extending_a_set_that_cannot_be_read_names_the_line_and_extends_the_default() {
    let mut sets = with(
        "child",
        "format = 1\nextends = \"lost\"\n[light]\nbg = \"#ffffff\"\n",
    );
    let r = palette(&sets, "child", Scheme::Light);
    let notice = only(&r.notices);
    assert_eq!(
        notice.problem,
        Problem::BadExtends {
            name: "lost".into()
        }
    );
    assert_eq!((notice.file.as_str(), notice.line), ("child.toml", Some(2)));
    assert_eq!(r.palette.neutral(Neutral::Bg), hex("#ffffff"));
    let default = default_palette(Scheme::Light);
    assert_eq!(
        r.palette.neutral(Neutral::Ink),
        default.neutral(Neutral::Ink)
    );

    sets.insert("lost", "lost.toml", b"format = 9\n");
    let r = palette(&sets, "child", Scheme::Light);
    assert_eq!(r.notices.len(), 1, "{:#?}", r.notices);
    assert_eq!(r.palette.neutral(Neutral::Bg), hex("#ffffff"));
}

#[test]
fn a_cycle_of_extends_is_refused() {
    let mut sets = with(
        "a",
        "format = 1\nextends = \"b\"\n[light]\nbg = \"#ffffff\"\n",
    );
    sets.insert("b", "b.toml", b"format = 1\nextends = \"a\"\n");
    sets.insert("self", "self.toml", b"format = 1\nextends = \"self\"\n");
    for name in ["a", "self"] {
        let r = palette(&sets, name, Scheme::Light);
        assert_eq!(only(&r.notices).problem, Problem::Cycle, "{name}");
        assert_eq!(r.palette, default_palette(Scheme::Light));
    }
}

#[test]
fn a_chain_of_eight_sets_is_read_and_of_nine_refused() {
    let mut sets = shipped();
    for i in 1..=9 {
        let parent = if i == 9 {
            "default".to_owned()
        } else {
            format!("s{}", i + 1)
        };
        let text = format!("format = 1\nextends = \"{parent}\"\n");
        sets.insert(&format!("s{i}"), &format!("s{i}.toml"), text.as_bytes());
    }
    assert_eq!(palette(&sets, "s2", Scheme::Light).notices, []);
    let r = palette(&sets, "s1", Scheme::Light);
    assert_eq!(only(&r.notices).problem, Problem::TooDeep);
}

#[test]
fn a_set_named_again_replaces_the_one_before() {
    let mut sets = shipped();
    sets.insert(
        "github",
        "mine/github.toml",
        b"format = 1\n[dark]\nbg = \"#000000\"\n",
    );
    let r = palette(&sets, "github", Scheme::Dark);
    assert_eq!(r.palette.neutral(Neutral::Bg), hex("#000000"));
    assert_eq!(
        r.palette.neutral(Neutral::Ink),
        default_palette(Scheme::Dark).neutral(Neutral::Ink)
    );
}

#[test]
fn a_person_s_failing_palette_is_used_and_warned_of() {
    let sets = with("dim", "format = 1\n[light]\nink = \"#bbbbbb\"\n");
    let r = palette(&sets, "dim", Scheme::Light);
    assert_eq!(r.notices, []);
    assert_eq!(r.palette.neutral(Neutral::Ink), hex("#bbbbbb"));
    let ink_on_bg = r.findings.iter().find_map(|f| match f.fault {
        Fault::Contrast {
            against,
            measured,
            needs,
        } if f.token == Token::Neutral(Neutral::Ink) && against == Token::Neutral(Neutral::Bg) => {
            Some((measured, needs))
        }
        _ => None,
    });
    let (measured, needs) = ink_on_bg.unwrap();
    assert_eq!(needs, 4.5);
    assert!(measured < 2.0, "{measured}");
}

/// A small, fixed generator, so a failure names its case.
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state >> 33
}

#[test]
fn no_bytes_make_a_set_panic() {
    let source = include_bytes!("../../sets/everforest.toml");
    let mut sets = shipped();
    let mut resolve = |bytes: &[u8]| {
        sets.insert("x", "x.toml", bytes);
        for scheme in BOTH {
            let choice = Choice {
                palette: "x",
                space: "x",
                letters: "x",
                roles: &[],
            };
            let _ = sets.resolve(&choice, scheme);
        }
    };
    for end in 0..=source.len() {
        resolve(&source[..end]);
    }
    let mut state = 7;
    for _ in 0..2_000 {
        let mut bytes = source.to_vec();
        for _ in 0..=next(&mut state) % 4 {
            let at = usize::try_from(next(&mut state)).unwrap() % bytes.len();
            bytes[at] = u8::try_from(next(&mut state) % 256).unwrap();
        }
        resolve(&bytes);
    }
}

#[test]
fn a_set_that_states_a_hue_s_solid_takes_none_of_that_hue_s_other_steps_from_its_parent() {
    // Everforest states each hue's large ink, fitted to its own solid; a new red must have its
    // own worked out, and a hue the set leaves alone keeps what Everforest states.
    let sets = with(
        "redder",
        "format = 1\nextends = \"everforest\"\n[dark]\nred = \"#ff3030\"\n",
    );
    let everforest = palette(&sets, "everforest", Scheme::Dark).palette;
    let redder = palette(&sets, "redder", Scheme::Dark).palette;
    let mut alone = stated_of(&everforest);
    alone.hue_mut(Hue::Red).solid = hex("#ff3030");
    let worked_out = native_tokens::resolve(&alone, Scheme::Dark, Roles::default());
    let large = Step::InkLarge;
    assert_eq!(redder.hue(Hue::Red, large), worked_out.hue(Hue::Red, large));
    assert_ne!(redder.hue(Hue::Red, large), everforest.hue(Hue::Red, large));
    assert_eq!(
        redder.hue(Hue::Blue, large),
        everforest.hue(Hue::Blue, large)
    );
}

#[test]
fn each_shipped_set_offers_the_families_it_states() {
    use native_tokens::Families;
    let sets = shipped();
    let palette = Families {
        palette: true,
        ..Families::NONE
    };
    for name in ["zen", "everforest", "github", "catppuccin"] {
        assert_eq!(sets.families(name), Some(palette), "{name}");
    }
    let space = Families {
        space: true,
        ..Families::NONE
    };
    assert_eq!(sets.families("compact"), Some(space));
    let letters = Families {
        letters: true,
        ..Families::NONE
    };
    assert_eq!(sets.families("sans"), Some(letters));
    assert_eq!(sets.families("default"), Some(Families::ALL));
    assert_eq!(sets.families("nowhere"), None);
    // A set that extends another offers what that one states.
    let mine = with(
        "mine",
        "format = 1\nextends = \"compact\"\n[dark]\nred = \"#ff4060\"\n",
    );
    assert_eq!(
        mine.families("mine"),
        Some(Families {
            palette: true,
            space: true,
            letters: false
        })
    );
}
