//! One scheme's palette: what a chain of sets states, and the whole of it once resolved.
//!
//! [`resolve`] keeps every stated value as it is and works out only what is unstated: the theme's
//! range, `bg.hover`, and each hue's tint, stroke, ink, and on. It never makes or mends a hue, and
//! never mends a stated value that fails its contrast or leaves its band: [`check`](crate::check)
//! reports that instead. Making and mending hues is authoring, done once by
//! `native/native-tokens/tools/palettes.py` to write the shipped files, which state its results.

use crate::color::{Color, from_lch, lch, mix, reach};
use crate::names::{Hue, Neutral, Role, Scheme, Step, Token};

/// The least OKLab distance `bg.hover` stands from `bg.control`, `bg`, and `bg.raised`.
const HOVER_APART: f64 = 0.035;
/// How far a tint stands from `bg`, before `bg.raised` is considered.
const TINT_REACH: f64 = 0.07;
/// The least OKLab distance a tint stands from `bg.raised`.
const TINT_APART: f64 = 0.04;
/// The contrast text needs.
const TEXT: f64 = 4.5;
/// The contrast a line or mark needs.
const MARK: f64 = 3.0;
/// One step of lightness, in OKLCH, in every search.
const STEP: f64 = 0.002;
/// How far past its own hues' lightness a measured range reaches.
const RANGE_LIGHTNESS: f64 = 0.03;
/// How far past its own hues' chroma a measured range reaches.
const RANGE_CHROMA: f64 = 0.015;

/// A theme's character: the range of OKLCH lightness and chroma its hues' tones keep to. A set
/// file states it as `range = { lightness = [from, to], chroma = [from, to] }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character {
    /// The least and the most lightness, from 0 to 1.
    pub lightness: [f64; 2],
    /// The least and the most chroma.
    pub chroma: [f64; 2],
}

impl Character {
    /// The range a palette's solids give it: from their least to their most lightness and
    /// chroma, reaching 0.03 past in lightness and 0.015 in chroma, and no chroma below 0.
    pub fn measured(solids: &[Color]) -> Self {
        let tones: Vec<(f64, f64)> = solids
            .iter()
            .map(|c| {
                let (l, c, _) = lch(*c);
                (l, c)
            })
            .collect();
        let least = |f: fn(&(f64, f64)) -> f64| tones.iter().map(f).fold(f64::INFINITY, f64::min);
        let most =
            |f: fn(&(f64, f64)) -> f64| tones.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        Self {
            lightness: [
                least(|t| t.0) - RANGE_LIGHTNESS,
                most(|t| t.0) + RANGE_LIGHTNESS,
            ],
            chroma: [
                (least(|t| t.1) - RANGE_CHROMA).max(0.0),
                most(|t| t.1) + RANGE_CHROMA,
            ],
        }
    }
}

/// What a hue states: its solid always, any other step if the set states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatedHue {
    /// The solid, the step a file states by the hue's name alone.
    pub solid: Color,
    /// The tint, worked out when `None`.
    pub tint: Option<Color>,
    /// The stroke, worked out when `None`.
    pub stroke: Option<Color>,
    /// The ink, worked out when `None`.
    pub ink: Option<Color>,
    /// The large ink, worked out when `None`.
    pub ink_large: Option<Color>,
    /// The on, worked out when `None`.
    pub on: Option<Color>,
}

impl StatedHue {
    /// A hue that states its solid alone.
    pub const fn solid(solid: Color) -> Self {
        Self {
            solid,
            tint: None,
            stroke: None,
            ink: None,
            ink_large: None,
            on: None,
        }
    }
}

/// One scheme's stated colors, merged along a chain of sets: every neutral but `bg.hover`, and
/// every hue's solid, are always stated, since the chain ends at the default set, which states
/// them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stated {
    /// The theme's character, measured from the solids when `None`.
    pub range: Option<Character>,
    /// `bg`.
    pub bg: Color,
    /// `bg.raised`.
    pub raised: Color,
    /// `bg.control`.
    pub control: Color,
    /// `bg.hover`, worked out when `None`.
    pub hover: Option<Color>,
    /// `rule`.
    pub rule: Color,
    /// `outline`.
    pub outline: Color,
    /// `ink`.
    pub ink: Color,
    /// `muted`.
    pub muted: Color,
    /// `faint`.
    pub faint: Color,
    /// Each hue, in the order of [`Hue::ALL`].
    pub hues: [StatedHue; 8],
}

impl Stated {
    /// The stated hue.
    pub const fn hue(&self, hue: Hue) -> &StatedHue {
        &self.hues[hue.index()]
    }

    /// The stated hue, to change.
    pub const fn hue_mut(&mut self, hue: Hue) -> &mut StatedHue {
        &mut self.hues[hue.index()]
    }
}

/// Which hue each role is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roles([Hue; 5]);

impl Roles {
    /// The hue a role is.
    pub const fn hue(&self, role: Role) -> Hue {
        self.0[role.index()]
    }

    /// Makes `role` this hue.
    pub const fn set(&mut self, role: Role, hue: Hue) {
        self.0[role.index()] = hue;
    }
}

impl Default for Roles {
    /// web-foundation's hooks: primary blue, accent magenta, success green, warning orange,
    /// danger red.
    fn default() -> Self {
        Self([Hue::Blue, Hue::Magenta, Hue::Green, Hue::Orange, Hue::Red])
    }
}

/// Every color token of one scheme, resolved. Only [`resolve`] makes one.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    scheme: Scheme,
    range: Character,
    neutrals: [Color; 9],
    hues: [[Color; 6]; 8],
    roles: Roles,
}

impl Palette {
    /// The scheme it was resolved for.
    pub const fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// The theme's character, as stated or measured.
    pub const fn range(&self) -> Character {
        self.range
    }

    /// A neutral.
    pub const fn neutral(&self, neutral: Neutral) -> Color {
        self.neutrals[neutral.index()]
    }

    /// One step of a hue.
    pub const fn hue(&self, hue: Hue, step: Step) -> Color {
        self.hues[hue.index()][step.index()]
    }

    /// One step of the hue a role is.
    pub const fn role(&self, role: Role, step: Step) -> Color {
        self.hue(self.roles.hue(role), step)
    }

    /// Which hue each role is.
    pub const fn roles(&self) -> Roles {
        self.roles
    }

    /// Any token.
    pub const fn get(&self, token: Token) -> Color {
        match token {
            Token::Neutral(n) => self.neutral(n),
            Token::Hue(h, s) => self.hue(h, s),
        }
    }
}

/// Every token of one scheme: the stated ones as stated, the rest worked out, in the order of
/// `context/tokens.md` §4.
///
/// 0. The range, if unstated: measured from the solids, by [`Character::measured`].
/// 1. `bg.hover`: `bg.control` moved away from `bg` until it stands 0.035 from `bg.control`,
///    `bg`, and `bg.raised`.
/// 2. Each tint: `bg` mixed toward the solid in OKLab, in steps of 0.01, until it stands 0.07
///    from `bg` and 0.04 from `bg.raised`.
/// 3. Each on: `bg` if it reads on the solid at 4.5, else `ink`.
/// 4. Each ink: the solid, moved until it holds 4.5 on every surface and its own tint.
/// 5. Each large ink: the ink, where it is inside the range's lightness; else the solid, moved
///    only until it holds 3.0 on `bg`, `bg.raised`, and its own tint.
/// 6. Each stroke: the softest color between the ink and `bg` that still holds 3.0 on `bg` and
///    `bg.raised`, and goes no further toward `bg` than the range's lightness.
///
/// Every candidate is rounded to 8 bits before it is measured, so resolving the result again
/// changes nothing.
pub fn resolve(stated: &Stated, scheme: Scheme, roles: Roles) -> Palette {
    let away = scheme.away();
    let range = stated.range.unwrap_or_else(|| {
        let solids = stated.hues.map(|h| h.solid);
        Character::measured(&solids)
    });
    let hover = stated.hover.unwrap_or_else(|| hover(stated, away));
    let surfaces = [stated.bg, stated.raised, stated.control, hover];
    let mut hues = [[Color::BLACK; 6]; 8];
    for hue in Hue::ALL {
        let given = stated.hue(hue);
        let solid = given.solid;
        let tint = given.tint.unwrap_or_else(|| tint(stated, solid));
        let on = given.on.unwrap_or(if stated.bg.contrast(solid) >= TEXT {
            stated.bg
        } else {
            stated.ink
        });
        let ink = given.ink.unwrap_or_else(|| {
            let against = [surfaces[0], surfaces[1], surfaces[2], surfaces[3], tint];
            reach(solid, &against, TEXT, away)
        });
        let ink_large = given.ink_large.unwrap_or_else(|| {
            let lightness = lch(ink).0;
            if range.lightness[0] <= lightness && lightness <= range.lightness[1] {
                ink
            } else {
                reach(solid, &[stated.bg, stated.raised, tint], MARK, away)
            }
        });
        let stroke = given
            .stroke
            .unwrap_or_else(|| stroke(stated, ink, range, away));
        let mut steps = [Color::BLACK; 6];
        steps[Step::Tint.index()] = tint;
        steps[Step::Stroke.index()] = stroke;
        steps[Step::Solid.index()] = solid;
        steps[Step::Ink.index()] = ink;
        steps[Step::InkLarge.index()] = ink_large;
        steps[Step::On.index()] = on;
        hues[hue.index()] = steps;
    }
    let mut neutrals = [Color::BLACK; 9];
    for (n, c) in [
        (Neutral::Bg, stated.bg),
        (Neutral::Raised, stated.raised),
        (Neutral::Control, stated.control),
        (Neutral::Hover, hover),
        (Neutral::Rule, stated.rule),
        (Neutral::Outline, stated.outline),
        (Neutral::Ink, stated.ink),
        (Neutral::Muted, stated.muted),
        (Neutral::Faint, stated.faint),
    ] {
        neutrals[n.index()] = c;
    }
    Palette {
        scheme,
        range,
        neutrals,
        hues,
        roles,
    }
}

fn hover(stated: &Stated, away: i32) -> Color {
    let (l, c, h) = lch(stated.control);
    let at = |i: i32| from_lch(l + f64::from(away * i) * STEP, c, h);
    let near = |color: Color| {
        [stated.control, stated.bg, stated.raised]
            .into_iter()
            .map(|s| color.distance(s))
            .fold(f64::INFINITY, f64::min)
            < HOVER_APART
    };
    let mut i = 0;
    while i < 200 && near(at(i)) {
        i += 1;
    }
    at(i)
}

fn tint(stated: &Stated, solid: Color) -> Color {
    // k is summed, not multiplied, as the script sums it, so each step lands on the same value.
    let mut k = 0.0;
    while k < 0.8 {
        let candidate = mix(stated.bg, solid, k);
        if candidate.distance(stated.bg) >= TINT_REACH
            && candidate.distance(stated.raised) >= TINT_APART
        {
            break;
        }
        k += 0.01;
    }
    mix(stated.bg, solid, k)
}

fn stroke(stated: &Stated, ink: Color, range: Character, away: i32) -> Color {
    let (l, c, h) = lch(ink);
    let mut stroke = ink;
    for i in 1..300 {
        let candidate = from_lch(l - f64::from(away * i) * STEP, c, h);
        let lightness = lch(candidate).0;
        // Toward bg is lighter in a light scheme and darker in a dark one.
        let past = if away > 0 {
            lightness < range.lightness[0]
        } else {
            lightness > range.lightness[1]
        };
        let bounds = candidate
            .contrast(stated.bg)
            .min(candidate.contrast(stated.raised))
            >= MARK;
        if !bounds || past {
            break;
        }
        stroke = candidate;
    }
    stroke
}
