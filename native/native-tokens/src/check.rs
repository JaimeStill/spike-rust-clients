//! The check of a resolved palette: every pair in §2's read-against table ([`READ`] and
//! [`APART`]); every hue's tones within its name's band ([`BANDS`]) and its theme's range; and,
//! as a backstop, every two hues at least [`HUES_APART`] apart on each tone.
//!
//! A finding is a warning. The loader still uses the palette, and says what fails.

use std::fmt;

use crate::color::lch;
use crate::names::{Hue, Neutral, Step, Token};
use crate::palette::Palette;

/// What a rule measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// WCAG 2's contrast ratio: the token is read on the other.
    Contrast,
    /// The distance in OKLab: the token is seen apart from the other.
    Distance,
}

/// The token a rule is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    /// One neutral.
    Neutral(Neutral),
    /// This step of every hue, each measured on its own.
    EachHue(Step),
}

/// What a rule's subject is measured against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Against {
    /// One neutral.
    Neutral(Neutral),
    /// This step of the subject's own hue.
    Own(Step),
    /// This step of every hue.
    Every(Step),
}

/// One row of the table: a subject, what it is measured against, how, and the least it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// The token measured.
    pub subject: Subject,
    /// Each token it is measured against.
    pub against: &'static [Against],
    /// How it is measured.
    pub measure: Measure,
    /// The least the measure may be.
    pub needs: f64,
}

const SURFACES_AND_TINTS: &[Against] = &[
    Against::Neutral(Neutral::Bg),
    Against::Neutral(Neutral::Raised),
    Against::Neutral(Neutral::Control),
    Against::Neutral(Neutral::Hover),
    Against::Every(Step::Tint),
];
const BG_RAISED: &[Against] = &[
    Against::Neutral(Neutral::Bg),
    Against::Neutral(Neutral::Raised),
];

/// What is read on what, and the contrast it needs.
pub const READ: &[Rule] = &[
    Rule {
        subject: Subject::Neutral(Neutral::Ink),
        against: SURFACES_AND_TINTS,
        measure: Measure::Contrast,
        needs: 4.5,
    },
    Rule {
        subject: Subject::Neutral(Neutral::Muted),
        against: SURFACES_AND_TINTS,
        measure: Measure::Contrast,
        needs: 4.5,
    },
    Rule {
        subject: Subject::Neutral(Neutral::Faint),
        against: &[
            Against::Neutral(Neutral::Bg),
            Against::Neutral(Neutral::Raised),
            Against::Neutral(Neutral::Control),
        ],
        measure: Measure::Contrast,
        needs: 3.0,
    },
    Rule {
        subject: Subject::Neutral(Neutral::Outline),
        against: BG_RAISED,
        measure: Measure::Contrast,
        needs: 3.0,
    },
    Rule {
        subject: Subject::EachHue(Step::Ink),
        against: &[
            Against::Neutral(Neutral::Bg),
            Against::Neutral(Neutral::Raised),
            Against::Neutral(Neutral::Control),
            Against::Neutral(Neutral::Hover),
            Against::Own(Step::Tint),
        ],
        measure: Measure::Contrast,
        needs: 4.5,
    },
    Rule {
        subject: Subject::EachHue(Step::InkLarge),
        against: &[
            Against::Neutral(Neutral::Bg),
            Against::Neutral(Neutral::Raised),
            Against::Own(Step::Tint),
        ],
        measure: Measure::Contrast,
        needs: 3.0,
    },
    Rule {
        subject: Subject::EachHue(Step::Stroke),
        against: BG_RAISED,
        measure: Measure::Contrast,
        needs: 3.0,
    },
    Rule {
        subject: Subject::EachHue(Step::On),
        against: &[Against::Own(Step::Solid)],
        measure: Measure::Contrast,
        needs: 4.5,
    },
];

/// What must be seen apart, and the least OKLab distance it needs.
pub const APART: &[Rule] = &[
    Rule {
        subject: Subject::Neutral(Neutral::Hover),
        against: &[
            Against::Neutral(Neutral::Control),
            Against::Neutral(Neutral::Bg),
            Against::Neutral(Neutral::Raised),
        ],
        measure: Measure::Distance,
        needs: 0.035,
    },
    Rule {
        subject: Subject::EachHue(Step::Tint),
        against: BG_RAISED,
        measure: Measure::Distance,
        needs: 0.04,
    },
];

/// The steps on which a hue keeps its name's band and its theme's range.
pub const TONES: [Step; 4] = [Step::Solid, Step::Ink, Step::InkLarge, Step::Stroke];

/// Each hue's band of OKLCH hue angles, from and to in degrees, going up around the circle: the
/// range of angles GitHub's, Catppuccin's, and Tailwind's palettes give the name, reaching
/// halfway to each neighbor's. Red's wraps through 0. `native/native-tokens/tools/palettes.py` measures them,
/// and the golden test compares these with its table.
pub const BANDS: [[f64; 2]; 8] = [
    [356.1, 34.7],
    [34.7, 60.2],
    [60.2, 113.5],
    [113.5, 166.2],
    [166.2, 236.4],
    [236.4, 278.5],
    [278.5, 313.5],
    [313.5, 356.1],
];

/// The least OKLab distance two hues keep on each of the steps, as a backstop: a warning that is
/// never mended.
pub const HUES_APART: (&[Step], f64) = (&[Step::Solid, Step::Ink, Step::Stroke], 0.07);

/// The band of a hue's name.
pub const fn band(hue: Hue) -> [f64; 2] {
    BANDS[hue.index()]
}

/// Whether an angle in degrees falls within a band, going up from its start.
pub fn in_band(angle: f64, band: [f64; 2]) -> bool {
    (angle - band[0]).rem_euclid(360.0) <= (band[1] - band[0]).rem_euclid(360.0)
}

/// What fails, and by how much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    /// Read on `against` at less contrast than it needs.
    Contrast {
        /// What it is read on.
        against: Token,
        /// The contrast.
        measured: f64,
        /// The least it needs.
        needs: f64,
    },
    /// Nearer to `against`, in OKLab, than it needs to be to be seen apart.
    Distance {
        /// What it is seen beside.
        against: Token,
        /// The distance.
        measured: f64,
        /// The least it needs.
        needs: f64,
    },
    /// A tone's hue angle, in degrees, outside its name's band.
    Band {
        /// The angle.
        angle: f64,
        /// The band, from and to.
        band: [f64; 2],
    },
    /// A tone's lightness outside its theme's range.
    Lightness {
        /// The lightness.
        measured: f64,
        /// The range, from and to.
        range: [f64; 2],
    },
    /// A tone's chroma outside its theme's range, or a tint's above it.
    Chroma {
        /// The chroma.
        measured: f64,
        /// The range, from and to.
        range: [f64; 2],
    },
    /// The backstop: nearer to another hue's same step than [`HUES_APART`].
    Near {
        /// The other hue's step.
        against: Token,
        /// The distance.
        measured: f64,
        /// The least it needs.
        needs: f64,
    },
}

/// A token that fails, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finding {
    /// The token measured.
    pub token: Token,
    /// What fails.
    pub fault: Fault,
}

impl fmt::Display for Finding {
    /// What fails, as a person reads it: the token, what it is measured against, and the measure beside the least
    /// it needs, such as `muted on bg: contrast 3.1:1, needs 4.5:1`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let token = self.token;
        match self.fault {
            Fault::Contrast {
                against,
                measured,
                needs,
            } => write!(
                f,
                "{token} on {against}: contrast {measured:.2}:1, needs {needs}:1"
            ),
            Fault::Distance {
                against,
                measured,
                needs,
            }
            | Fault::Near {
                against,
                measured,
                needs,
            } => write!(
                f,
                "{token} beside {against}: {measured:.3} apart, needs {needs}"
            ),
            Fault::Band { angle, band } => write!(
                f,
                "{token}: hue {angle:.0}\u{b0}, outside {:.0}\u{b0} to {:.0}\u{b0}",
                band[0], band[1]
            ),
            Fault::Lightness { measured, range } => write!(
                f,
                "{token}: lightness {measured:.3}, outside {:.3} to {:.3}",
                range[0], range[1]
            ),
            Fault::Chroma { measured, range } => write!(
                f,
                "{token}: chroma {measured:.3}, outside {:.3} to {:.3}",
                range[0], range[1]
            ),
        }
    }
}

impl Finding {
    /// Whether `other` is the same failure, whatever it measures: the same token, failing the same rule against
    /// the same token, as a linter matches a warning to its baseline's by place.
    pub fn is_same_as(&self, other: &Self) -> bool {
        let against = |fault: &Fault| match *fault {
            Fault::Contrast { against, .. }
            | Fault::Distance { against, .. }
            | Fault::Near { against, .. } => Some(against),
            Fault::Band { .. } | Fault::Lightness { .. } | Fault::Chroma { .. } => None,
        };
        self.token == other.token
            && std::mem::discriminant(&self.fault) == std::mem::discriminant(&other.fault)
            && against(&self.fault) == against(&other.fault)
    }

    /// How far short of what it needs it falls: below the least it needs, or outside its band or range, in the
    /// measure's own unit.
    pub fn shortfall(&self) -> f64 {
        let outside =
            |value: f64, range: [f64; 2]| (range[0] - value).max(value - range[1]).max(0.0);
        match self.fault {
            Fault::Contrast {
                measured, needs, ..
            }
            | Fault::Distance {
                measured, needs, ..
            }
            | Fault::Near {
                measured, needs, ..
            } => needs - measured,
            Fault::Band { angle, band } => {
                let from = |edge: f64| {
                    let apart = (angle - edge).rem_euclid(360.0);
                    apart.min(360.0 - apart)
                };
                from(band[0]).min(from(band[1]))
            }
            Fault::Lightness { measured, range } | Fault::Chroma { measured, range } => {
                outside(measured, range)
            }
        }
    }

    /// Whether it is a failure a baseline has, `kept`, and no worse than there: a set keeps a warning only where it
    /// didn't make it, nor make it worse.
    pub fn is_kept_from(&self, kept: &Self) -> bool {
        // What two resolves of one value measure differs by rounding alone.
        const ROUNDING: f64 = 1e-9;
        self.is_same_as(kept) && self.shortfall() <= kept.shortfall() + ROUNDING
    }

    /// Whether it is a note by rule rather than a failure: a hue's running text outside its
    /// theme's range, where contrast wins (Jaime's rule, `context/tokens.md` §4).
    pub const fn is_note(&self) -> bool {
        matches!(self.token, Token::Hue(_, Step::Ink))
            && matches!(self.fault, Fault::Lightness { .. } | Fault::Chroma { .. })
    }
}

/// Every finding of the palette: the read-against table's in its order, then each hue's band
/// and range, then the backstop.
pub fn check(palette: &Palette) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in READ.iter().chain(APART) {
        let subjects: Vec<(Token, Option<Hue>)> = match rule.subject {
            Subject::Neutral(n) => vec![(Token::Neutral(n), None)],
            Subject::EachHue(s) => Hue::ALL.map(|h| (Token::Hue(h, s), Some(h))).to_vec(),
        };
        for (token, own) in subjects {
            for against in rule.against.iter().flat_map(|a| expand(*a, own)) {
                let (x, y) = (palette.get(token), palette.get(against));
                let (measured, needs) = match rule.measure {
                    Measure::Contrast => (x.contrast(y), rule.needs),
                    Measure::Distance => (x.distance(y), rule.needs),
                };
                if measured < needs {
                    let fault = match rule.measure {
                        Measure::Contrast => Fault::Contrast {
                            against,
                            measured,
                            needs,
                        },
                        Measure::Distance => Fault::Distance {
                            against,
                            measured,
                            needs,
                        },
                    };
                    findings.push(Finding { token, fault });
                }
            }
        }
    }
    let range = palette.range();
    let within = |v: f64, r: [f64; 2]| r[0] <= v && v <= r[1];
    for hue in Hue::ALL {
        for step in TONES {
            let token = Token::Hue(hue, step);
            let (lightness, chroma, angle) = lch(palette.get(token));
            let band = band(hue);
            if !in_band(angle, band) {
                findings.push(Finding {
                    token,
                    fault: Fault::Band { angle, band },
                });
            }
            if !within(lightness, range.lightness) {
                let fault = Fault::Lightness {
                    measured: lightness,
                    range: range.lightness,
                };
                findings.push(Finding { token, fault });
            }
            if !within(chroma, range.chroma) {
                let fault = Fault::Chroma {
                    measured: chroma,
                    range: range.chroma,
                };
                findings.push(Finding { token, fault });
            }
        }
        let token = Token::Hue(hue, Step::Tint);
        let (_, chroma, _) = lch(palette.get(token));
        if chroma > range.chroma[1] {
            let fault = Fault::Chroma {
                measured: chroma,
                range: range.chroma,
            };
            findings.push(Finding { token, fault });
        }
    }
    let (steps, needs) = HUES_APART;
    for &step in steps {
        for (i, &a) in Hue::ALL.iter().enumerate() {
            for &b in &Hue::ALL[i + 1..] {
                let (token, against) = (Token::Hue(a, step), Token::Hue(b, step));
                let measured = palette.get(token).distance(palette.get(against));
                if measured < needs {
                    let fault = Fault::Near {
                        against,
                        measured,
                        needs,
                    };
                    findings.push(Finding { token, fault });
                }
            }
        }
    }
    findings
}

fn expand(against: Against, own: Option<Hue>) -> Vec<Token> {
    match (against, own) {
        (Against::Neutral(n), _) => vec![Token::Neutral(n)],
        (Against::Own(s), Some(h)) => vec![Token::Hue(h, s)],
        // A neutral's rule never names its own hue; the table above has none.
        (Against::Own(_), None) => Vec::new(),
        (Against::Every(s), _) => Hue::ALL.map(|h| Token::Hue(h, s)).to_vec(),
    }
}
