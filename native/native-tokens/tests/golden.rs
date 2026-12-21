//! Every shipped scheme, resolved and checked, compared exactly with what
//! `native/native-tokens/tools/palettes.py --emit` resolved from the same files: `golden/resolved.txt`.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use native_tokens::{
    BANDS, Character, Choice, Fault, Finding, Hue, Neutral, Scheme, Sets, Stated, StatedHue, Step,
    Token, resolve,
};

const GOLDEN: &str = include_str!("golden/resolved.txt");

fn token(name: &str) -> Token {
    if let Some(n) = Neutral::ALL.into_iter().find(|n| n.name() == name) {
        return Token::Neutral(n);
    }
    let (hue, step) = name.split_once('.').unwrap();
    let step = Step::ALL.into_iter().find(|s| s.name() == step).unwrap();
    Token::Hue(Hue::named(hue).unwrap(), step)
}

fn scheme(name: &str) -> Scheme {
    match name {
        "light" => Scheme::Light,
        "dark" => Scheme::Dark,
        other => panic!("no scheme {other}"),
    }
}

fn lines() -> impl Iterator<Item = Vec<&'static str>> {
    GOLDEN
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split(' ').collect())
}

/// A number as Rust writes it, so the script's spelling of the same value doesn't matter.
fn number(text: &str) -> String {
    text.parse::<f64>().unwrap().to_string()
}

/// A finding as the golden table writes it, after its palette and scheme.
fn written(f: &Finding) -> String {
    let t = f.token;
    let kind = if f.is_note() { "note" } else { "finding" };
    match f.fault {
        Fault::Contrast {
            against,
            measured,
            needs,
        }
        | Fault::Distance {
            against,
            measured,
            needs,
        } => {
            format!("{kind} {t} {against} {measured:.3} {needs}")
        }
        Fault::Band { angle, band } => {
            format!("{kind} {t} band {angle:.1} {} {}", band[0], band[1])
        }
        Fault::Lightness { measured, range } => {
            format!(
                "{kind} {t} lightness {measured:.3} {} {}",
                range[0], range[1]
            )
        }
        Fault::Chroma { measured, range } => {
            format!("{kind} {t} chroma {measured:.3} {} {}", range[0], range[1])
        }
        Fault::Near {
            against,
            measured,
            needs,
        } => {
            format!("backstop {t} {against} {measured:.3} {needs}")
        }
    }
}

/// The golden lines of one palette and scheme: its colors, then its findings and warnings.
fn expected(palette: &str, scheme_name: &str) -> (Vec<(Token, String)>, Vec<String>) {
    let mut colors = Vec::new();
    let mut findings = Vec::new();
    for words in lines().filter(|w| w[0] == palette && w[1] == scheme_name) {
        match words[2] {
            "finding" | "note" if matches!(words[4], "band" | "lightness" | "chroma") => findings
                .push(format!(
                    "{} {} {} {} {} {}",
                    words[2],
                    words[3],
                    words[4],
                    words[5],
                    number(words[6]),
                    number(words[7])
                )),
            "finding" | "note" | "backstop" => findings.push(format!(
                "{} {} {} {} {}",
                words[2],
                words[3],
                words[4],
                words[5],
                number(words[6])
            )),
            "measured" | "unstated" => {}
            name => colors.push((token(name), words[3].to_owned())),
        }
    }
    (colors, findings)
}

#[test]
fn the_bands_are_the_script_s() {
    let bands: Vec<(Hue, [f64; 2])> = lines()
        .filter(|w| w[0] == "band")
        .map(|w| {
            (
                Hue::named(w[1]).unwrap(),
                [w[2].parse().unwrap(), w[3].parse().unwrap()],
            )
        })
        .collect();
    assert_eq!(bands, Hue::ALL.map(|h| (h, BANDS[h as usize])));
}

#[test]
fn a_range_is_measured_from_the_solids_as_the_script_measures_it() {
    let sets = Sets::shipped().unwrap();
    let mut compared = 0;
    for words in lines().filter(|w| w.get(2) == Some(&"measured")) {
        let choice = Choice {
            palette: words[0],
            ..Choice::default()
        };
        let p = sets.resolve(&choice, scheme(words[1])).palette;
        let solids = Hue::ALL.map(|h| p.hue(h, Step::Solid));
        let m = Character::measured(&solids);
        let got = [m.lightness, m.chroma].concat();
        for (g, w) in got.iter().zip(&words[3..7]) {
            // Natively the same as the script's, bit for bit. Compiled to WebAssembly, Rust's own
            // libm rounds pow, atan2, and hypot apart from glibc's by up to 2 units in the last
            // place (measured on these eight); every 8-bit color still matches exactly.
            let w: f64 = w.parse().unwrap();
            let apart = g.to_bits().abs_diff(w.to_bits());
            assert!(apart <= 4, "{} {}: {g} not {w}", words[0], words[1]);
        }
        compared += 1;
    }
    assert_eq!(compared, 8);
}

#[test]
fn a_large_ink_left_unstated_is_worked_out_as_the_script_works_it_out() {
    let sets = Sets::shipped().unwrap();
    let mut compared = 0;
    for words in lines().filter(|w| w.get(2) == Some(&"unstated")) {
        let choice = Choice {
            palette: words[0],
            ..Choice::default()
        };
        let p = sets.resolve(&choice, scheme(words[1])).palette;
        let mut stated = Stated {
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
        };
        stated.hover = Some(p.neutral(Neutral::Hover));
        let again = resolve(&stated, scheme(words[1]), p.roles());
        let Token::Hue(hue, Step::InkLarge) = token(words[3]) else {
            panic!("{}", words[3]);
        };
        let got = again.hue(hue, Step::InkLarge).to_string();
        assert_eq!(got, words[4], "{} {} {}", words[0], words[1], words[3]);
        compared += 1;
    }
    assert_eq!(compared, 8 * 8);
}

#[test]
fn every_shipped_scheme_resolves_and_checks_exactly_as_the_script_does() {
    let sets = Sets::shipped().unwrap();
    let mut compared = 0;
    for palette in ["zen", "everforest", "github", "catppuccin"] {
        for scheme_name in ["light", "dark"] {
            let choice = Choice {
                palette,
                ..Choice::default()
            };
            let resolved = sets.resolve(&choice, scheme(scheme_name));
            assert!(resolved.notices.is_empty(), "{:?}", resolved.notices);
            let (colors, findings) = expected(palette, scheme_name);
            assert_eq!(colors.len(), 9 + 8 * 6, "{palette} {scheme_name}");
            let wrong: Vec<String> = colors
                .iter()
                .filter(|(t, hex)| resolved.palette.get(*t).to_string() != *hex)
                .map(|(t, hex)| format!("{t}: {} not {hex}", resolved.palette.get(*t)))
                .collect();
            assert!(wrong.is_empty(), "{palette} {scheme_name}: {wrong:#?}");
            let found: Vec<String> = resolved.findings.iter().map(written).collect();
            assert_eq!(found, findings, "{palette} {scheme_name}");
            compared += colors.len() + findings.len();
        }
    }
    assert_eq!(compared, 8 * 57 + 15 + 21 + 38);
}
