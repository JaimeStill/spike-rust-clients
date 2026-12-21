//! The sets a program knows, by name, and resolving a choice of three of them.
//!
//! The shipped sets are TOML compiled in and read by the same parser as a person's file. A set
//! named again replaces the one before it, so a caller adds sources from the lowest precedence
//! up. Every chain ends at `default`, beneath which lies the shipped default, read once and
//! complete, so no chain can leave a token unstated.

use std::collections::BTreeMap;

use crate::check::{Finding, check};
use crate::color::Color;
use crate::names::{Hue, Neutral, Role, Scheme, Step};
use crate::palette::{Palette, Roles, Stated, StatedHue, resolve};
use crate::set::{Layer, Notice, Problem, Set, parse};

/// The most sets a chain of `extends` may pass through below the one named, `default` aside.
pub const MAX_DEPTH: usize = 8;

/// The name every chain ends at.
pub const DEFAULT: &str = "default";

/// The shipped set whose palette the default's is, for a reader to name it by: Zen. A test holds
/// the two equal.
pub const DEFAULT_PALETTE: &str = "zen";

/// The shipped sets: each name, and its file.
const SHIPPED: [(&str, &str); 7] = [
    ("default", include_str!("../sets/default.toml")),
    ("zen", include_str!("../sets/zen.toml")),
    ("everforest", include_str!("../sets/everforest.toml")),
    ("github", include_str!("../sets/github.toml")),
    ("catppuccin", include_str!("../sets/catppuccin.toml")),
    ("compact", include_str!("../sets/compact.toml")),
    ("sans", include_str!("../sets/sans.toml")),
];

/// A set's spaces, as stated; sizes in pixels are the theme's to work out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// `space.base` in em, at 360 and at 1280 px wide.
    pub base: [f64; 2],
    /// `radius.base` in em.
    pub radius: f64,
    /// `width.thin` in physical pixels, before the display's scale.
    pub thin: f64,
    /// `width.thick` in physical pixels, before the display's scale.
    pub thick: f64,
}

/// Line heights, as a multiple of the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leading {
    /// Running text, and code.
    pub body: f64,
    /// Controls.
    pub ui: f64,
    /// Headings.
    pub heading: f64,
}

/// A set's type, as stated.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    /// `font.body`: families for reading, in order of preference.
    pub body: Vec<String>,
    /// `font.ui`: families for controls and headings.
    pub ui: Vec<String>,
    /// `font.code`: families for code.
    pub code: Vec<String>,
    /// The line heights.
    pub leading: Leading,
    /// `weight.strong`: labels, headings, names.
    pub strong: u16,
}

/// The three names a person's settings hold, each choosing its own family from the set it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<'a> {
    /// The set whose colors and roles are used.
    pub palette: &'a str,
    /// The set whose spaces are used.
    pub space: &'a str,
    /// The set whose type is used.
    pub letters: &'a str,
    /// The roles an app states over every palette's, as an app's own CSS layer sets a hook over its theme's: the
    /// client's accent is each palette's cyan.
    pub roles: &'a [(Role, Hue)],
}

impl Default for Choice<'_> {
    /// `default` for all three, and no roles over them.
    fn default() -> Self {
        Self {
            palette: DEFAULT,
            space: DEFAULT,
            letters: DEFAULT,
            roles: &[],
        }
    }
}

/// Which of a set's three families it states anything of, and so which settings offer it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Families {
    /// Colors or roles.
    pub palette: bool,
    /// Spaces, corners, or widths.
    pub space: bool,
    /// Type.
    pub letters: bool,
}

impl Families {
    /// All three.
    pub const ALL: Self = Self {
        palette: true,
        space: true,
        letters: true,
    };
    /// None of them.
    pub const NONE: Self = Self {
        palette: false,
        space: false,
        letters: false,
    };

    const fn or(self, other: Self) -> Self {
        Self {
            palette: self.palette || other.palette,
            space: self.space || other.space,
            letters: self.letters || other.letters,
        }
    }
}

/// A choice, resolved for one scheme, with what the reader should be told.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    /// Every color token.
    pub palette: Palette,
    /// The spaces.
    pub space: Space,
    /// The type.
    pub letters: Letters,
    /// Each set that was missing or damaged, and each value ignored, along the three chains;
    /// each once.
    pub notices: Vec<Notice>,
    /// The palette's failing pairs: warnings, since the palette is still used.
    pub findings: Vec<Finding>,
}

/// The shipped default, complete: what lies beneath every chain.
#[derive(Clone, Debug)]
struct Base {
    light: Stated,
    dark: Stated,
    roles: Roles,
    space: Space,
    letters: Letters,
}

/// A set by name: read, or refused with the notice that says why.
#[derive(Clone, Debug)]
enum Entry {
    Read(Box<Set>),
    Refused(Notice),
}

/// The sets a program knows, by name.
#[derive(Clone, Debug)]
pub struct Sets {
    base: Base,
    sets: BTreeMap<String, Entry>,
}

impl Sets {
    /// The shipped sets: `default` (Zen, regular space, mono type), `zen`, `everforest`,
    /// `github`, `catppuccin`, `compact`, and `sans`.
    ///
    /// # Errors
    ///
    /// The notice of the shipped default, if it is unreadable or leaves a token unstated. Only a
    /// broken build can do that, and a test reads every shipped set.
    pub fn shipped() -> Result<Self, Notice> {
        let origin = |name: &str| format!("shipped/{name}.toml");
        let default = parse(&origin(DEFAULT), SHIPPED[0].1.as_bytes())?;
        let base = complete(&default)?;
        let mut sets = Self {
            base,
            sets: BTreeMap::new(),
        };
        for (name, text) in SHIPPED {
            sets.insert(name, &origin(name), text.as_bytes());
        }
        Ok(sets)
    }

    /// Reads a set and knows it by `name`, replacing any set of that name. `origin` names its
    /// file in notices. A file that can't be read is kept as refused, so that choosing it says
    /// why.
    pub fn insert(&mut self, name: &str, origin: &str, bytes: &[u8]) {
        let entry = match parse(origin, bytes) {
            Ok(set) => Entry::Read(Box::new(set)),
            Err(notice) => Entry::Refused(notice),
        };
        self.sets.insert(name.to_owned(), entry);
    }

    /// Knows a set by `name` that couldn't be read, by the notice that says why, so that choosing
    /// it says so; replacing any set of that name.
    pub fn refuse(&mut self, name: &str, notice: Notice) {
        self.sets.insert(name.to_owned(), Entry::Refused(notice));
    }

    /// The names of the sets known, read or refused, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.sets.keys().map(String::as_str)
    }

    /// Which families the set of this name offers: those it, or a set it extends other than the
    /// default, states anything of; every family, for the default. `None` for a set that is
    /// missing or refused.
    pub fn families(&self, name: &str) -> Option<Families> {
        if name == DEFAULT {
            return Some(Families::ALL);
        }
        let mut notices = Vec::new();
        let chain = self.chain(name, &mut notices);
        if chain.is_empty() {
            return None;
        }
        let default = self.default_set();
        let below_default = chain.iter().filter(|set| !std::ptr::eq(**set, default));
        Some(below_default.fold(Families::NONE, |all, set| all.or(set.families())))
    }

    /// The set the set of this name is laid over: the one it says it extends, or else the default. `None` for a
    /// set that is missing or refused.
    pub fn extends(&self, name: &str) -> Option<&str> {
        match self.sets.get(name) {
            Some(Entry::Read(set)) => Some(
                set.extends
                    .as_ref()
                    .map_or(DEFAULT, |(parent, _)| parent.as_str()),
            ),
            _ => None,
        }
    }

    /// Whether a set of this name is read, and so can be resolved for itself.
    pub fn is_read(&self, name: &str) -> bool {
        matches!(self.sets.get(name), Some(Entry::Read(_)))
    }

    fn default_set(&self) -> *const Set {
        match self.sets.get(DEFAULT) {
            Some(Entry::Read(set)) => &**set,
            _ => std::ptr::null(),
        }
    }

    /// What a reader choosing the set of this name is told: its own notices, and those of its
    /// chain of `extends`, such as a cycle, each once.
    pub fn told(&self, name: &str) -> Vec<Notice> {
        let mut told = self.notices(name).to_vec();
        let mut chain = Vec::new();
        for set in self.chain(name, &mut chain) {
            for notice in &set.notices {
                if !told.contains(notice) {
                    told.push(notice.clone());
                }
            }
        }
        for notice in chain {
            if !told.contains(&notice) {
                told.push(notice);
            }
        }
        told
    }

    /// The notices of one set alone: why it was refused, or what in it was ignored.
    pub fn notices(&self, name: &str) -> &[Notice] {
        match self.sets.get(name) {
            Some(Entry::Read(set)) => &set.notices,
            Some(Entry::Refused(notice)) => std::slice::from_ref(notice),
            None => &[],
        }
    }

    /// Resolves a choice for one scheme: each family merged along its set's chain over the
    /// default, the palette's unstated steps worked out, and the palette checked. A missing or
    /// damaged set gives way to the default for its family, with a notice; it never fails.
    pub fn resolve(&self, choice: &Choice<'_>, scheme: Scheme) -> Resolved {
        let mut notices = Vec::new();
        let palette_chain = self.chain(choice.palette, &mut notices);
        let space_chain = self.chain(choice.space, &mut notices);
        let letters_chain = self.chain(choice.letters, &mut notices);

        let mut stated = match scheme {
            Scheme::Light => self.base.light,
            Scheme::Dark => self.base.dark,
        };
        let mut roles = self.base.roles;
        for set in palette_chain.iter().rev() {
            let layer = match scheme {
                Scheme::Light => &set.light,
                Scheme::Dark => &set.dark,
            };
            apply(&mut stated, layer);
            for role in Role::ALL {
                if let Some(hue) = set.roles[role.index()] {
                    roles.set(role, hue);
                }
            }
        }
        for (role, hue) in choice.roles {
            roles.set(*role, *hue);
        }
        let mut space = self.base.space;
        for set in space_chain.iter().rev() {
            let s = &set.space;
            space.base = s.base.unwrap_or(space.base);
            space.radius = s.radius.unwrap_or(space.radius);
            space.thin = s.thin.unwrap_or(space.thin);
            space.thick = s.thick.unwrap_or(space.thick);
        }
        let mut letters = self.base.letters.clone();
        for set in letters_chain.iter().rev() {
            let l = &set.letters;
            for (to, from) in [
                (&mut letters.body, &l.body),
                (&mut letters.ui, &l.ui),
                (&mut letters.code, &l.code),
            ] {
                if let Some(from) = from {
                    to.clone_from(from);
                }
            }
            let leading = &mut letters.leading;
            for (to, from) in [&mut leading.body, &mut leading.ui, &mut leading.heading]
                .into_iter()
                .zip(l.leading)
            {
                *to = from.unwrap_or(*to);
            }
            letters.strong = l.strong.unwrap_or(letters.strong);
        }

        for set in palette_chain
            .iter()
            .chain(&space_chain)
            .chain(&letters_chain)
        {
            for notice in &set.notices {
                if !notices.contains(notice) {
                    notices.push(notice.clone());
                }
            }
        }
        let palette = resolve(&stated, scheme, roles);
        let findings = check(&palette);
        Resolved {
            palette,
            space,
            letters,
            notices,
            findings,
        }
    }

    /// The sets from `name` down to `default`, nearest first; empty, with a notice, when the
    /// default must stand in for the whole family.
    fn chain(&self, name: &str, notices: &mut Vec<Notice>) -> Vec<&Set> {
        let mut note = |notice: Notice| {
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        };
        let first = match self.sets.get(name) {
            Some(Entry::Read(set)) => &**set,
            Some(Entry::Refused(notice)) => {
                note(notice.clone());
                return Vec::new();
            }
            None => {
                note(Notice {
                    file: name.to_owned(),
                    line: None,
                    problem: Problem::Missing,
                });
                return Vec::new();
            }
        };
        let mut names = vec![name];
        let mut chain = vec![first];
        let mut set = first;
        let mut current = name;
        while current != DEFAULT {
            let (parent, line) = match &set.extends {
                Some((parent, line)) => (parent.as_str(), Some(*line)),
                None => (DEFAULT, None),
            };
            let refuse = |problem| Notice {
                file: first.origin.clone(),
                line: None,
                problem,
            };
            if names.contains(&parent) {
                note(refuse(Problem::Cycle));
                return Vec::new();
            }
            if parent != DEFAULT && names.len() >= MAX_DEPTH {
                note(refuse(Problem::TooDeep));
                return Vec::new();
            }
            let next = match self.sets.get(parent) {
                Some(Entry::Read(next)) => Some(&**next),
                Some(Entry::Refused(notice)) if parent == DEFAULT => {
                    note(notice.clone());
                    None
                }
                None if parent == DEFAULT => None,
                _ => {
                    note(Notice {
                        file: set.origin.clone(),
                        line,
                        problem: Problem::BadExtends {
                            name: parent.to_owned(),
                        },
                    });
                    // The default stands in for the parent it can't read.
                    match self.sets.get(DEFAULT) {
                        Some(Entry::Read(default)) => chain.push(&**default),
                        Some(Entry::Refused(notice)) => note(notice.clone()),
                        None => {}
                    }
                    None
                }
            };
            let Some(next) = next else { break };
            names.push(parent);
            chain.push(next);
            set = next;
            current = parent;
        }
        chain
    }
}

/// Lays what a set states for one scheme over what is stated beneath it.
fn apply(stated: &mut Stated, layer: &Layer) {
    let neutrals = &layer.neutrals;
    let set = |n: Neutral, to: &mut Color| {
        if let Some(c) = neutrals[n.index()] {
            *to = c;
        }
    };
    set(Neutral::Bg, &mut stated.bg);
    set(Neutral::Raised, &mut stated.raised);
    set(Neutral::Control, &mut stated.control);
    set(Neutral::Rule, &mut stated.rule);
    set(Neutral::Outline, &mut stated.outline);
    set(Neutral::Ink, &mut stated.ink);
    set(Neutral::Muted, &mut stated.muted);
    set(Neutral::Faint, &mut stated.faint);
    if let Some(c) = neutrals[Neutral::Hover.index()] {
        stated.hover = Some(c);
    }
    let restates_a_solid = layer.hues.iter().any(|h| h[Step::Solid.index()].is_some());
    match layer.range {
        Some(range) => stated.range = Some(range),
        // A range the parent measured from its own solids says nothing of these: resolve
        // measures one from the solids this set resolves with.
        None if restates_a_solid => stated.range = None,
        None => {}
    }
    for hue in Hue::ALL {
        let steps = &layer.hues[hue.index()];
        let to = stated.hue_mut(hue);
        let step = |s: Step| steps[s.index()];
        if let Some(c) = step(Step::Solid) {
            // Every other step a set extends was worked out from, or fitted to, another solid.
            *to = StatedHue::solid(c);
        }
        for (s, slot) in [
            (Step::Tint, &mut to.tint),
            (Step::Stroke, &mut to.stroke),
            (Step::Ink, &mut to.ink),
            (Step::InkLarge, &mut to.ink_large),
            (Step::On, &mut to.on),
        ] {
            if let Some(c) = step(s) {
                *slot = Some(c);
            }
        }
    }
}

/// The default set as a whole, or the notice naming the first token it leaves unstated.
fn complete(set: &Set) -> Result<Base, Notice> {
    let missing = |key: String| Notice {
        file: set.origin.clone(),
        line: None,
        problem: Problem::Incomplete { key },
    };
    let stated = |layer: &Layer, scheme: &str| -> Result<Stated, Notice> {
        let neutral = |n: Neutral| {
            layer.neutrals[n.index()].ok_or_else(|| missing(format!("{scheme}.{}", n.key())))
        };
        let mut hues = [StatedHue::solid(Color::BLACK); 8];
        for hue in Hue::ALL {
            let solid = layer.hues[hue.index()][Step::Solid.index()]
                .ok_or_else(|| missing(format!("{scheme}.{}", hue.name())))?;
            hues[hue.index()] = StatedHue::solid(solid);
        }
        let mut stated = Stated {
            bg: neutral(Neutral::Bg)?,
            raised: neutral(Neutral::Raised)?,
            control: neutral(Neutral::Control)?,
            range: None,
            hover: None,
            rule: neutral(Neutral::Rule)?,
            outline: neutral(Neutral::Outline)?,
            ink: neutral(Neutral::Ink)?,
            muted: neutral(Neutral::Muted)?,
            faint: neutral(Neutral::Faint)?,
            hues,
        };
        apply(&mut stated, layer);
        Ok(stated)
    };
    let mut roles = Roles::default();
    for role in Role::ALL {
        if let Some(hue) = set.roles[role.index()] {
            roles.set(role, hue);
        }
    }
    let s = &set.space;
    let space = Space {
        base: s.base.ok_or_else(|| missing("space.base".into()))?,
        radius: s.radius.ok_or_else(|| missing("space.radius".into()))?,
        thin: s.thin.ok_or_else(|| missing("space.thin".into()))?,
        thick: s.thick.ok_or_else(|| missing("space.thick".into()))?,
    };
    let l = &set.letters;
    let family = |f: &Option<Vec<String>>, key: &str| f.clone().ok_or_else(|| missing(key.into()));
    let lead = |i: usize, key: &str| l.leading[i].ok_or_else(|| missing(key.into()));
    let letters = Letters {
        body: family(&l.body, "type.body")?,
        ui: family(&l.ui, "type.ui")?,
        code: family(&l.code, "type.code")?,
        leading: Leading {
            body: lead(0, "type.leading.body")?,
            ui: lead(1, "type.leading.ui")?,
            heading: lead(2, "type.leading.heading")?,
        },
        strong: l.strong.ok_or_else(|| missing("type.strong".into()))?,
    };
    if !set.notices.is_empty() {
        return Err(set.notices[0].clone());
    }
    Ok(Base {
        light: stated(&set.light, "light")?,
        dark: stated(&set.dark, "dark")?,
        roles,
        space,
        letters,
    })
}
