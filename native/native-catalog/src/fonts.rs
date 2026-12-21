//! The fonts: the faces a token set's family stacks name, found among the shipped faces, the system's, and the
//! person's own folder, and resolved along each stack as CSS resolves `font-family`.
//!
//! **Owns** the shipped faces (`fonts/`, OFL-1.1, their licences beside them). **Derives** a [`Fallback`] for each
//! stack: the first family the machine has, the ones before it it lacks, and the faces it is drawn in, which a
//! [`Feed`] hands to a backend. **Keeps** the font collection's index of the system's families, which goes stale
//! when fonts are installed; a caller reads it again with [`Fonts::read`].
//!
//! A generic name in a stack resolves as a browser on the same desktop resolves it: `ui-monospace` to the desktop's
//! own monospace face where [`Desktop`] names one, else to `monospace`; `monospace`, `sans-serif`, `serif` and
//! `system-ui` to what the system's font configuration says (fontconfig on Linux). A stack that resolves to
//! nothing, as on a machine with no fonts but the shipped ones, falls back to the shipped face of its kind.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use fontique::{
    Blob, Collection, CollectionOptions, FamilyInfo, FontInfo, FontStyle, FontWidth, GenericFamily,
};

/// The shipped sans face: Inter, a variable font with a weight axis.
const SANS: &[u8] = include_bytes!("../fonts/inter/Inter.ttf");
/// The shipped monospace face: JetBrains Mono, a variable font with a weight axis.
const MONO: &[u8] = include_bytes!("../fonts/jetbrains-mono/JetBrainsMono.ttf");

/// The most faces a family is drawn in: regular and bold, upright and italic. A family of many files, such as one
/// with every weight and width, is held to the four a style can ask for.
pub const MAX_FACES: usize = 4;

/// The most bytes of one face read, so that a damaged or hostile file can't fill memory: larger than any face of a
/// Latin family, and than the CJK faces of Noto, 20 MiB.
pub const MAX_FACE_BYTES: usize = 32 << 20;

/// One face of a family, as a backend loads it.
#[derive(Clone, PartialEq, Eq)]
pub struct Face {
    /// The family, as the face names itself.
    pub family: String,
    /// The font file's bytes.
    pub data: Arc<[u8]>,
    /// Which face of a collection file it is.
    pub index: u32,
    /// Its weight, 100 to 900; the default of a variable face's range.
    pub weight: u16,
    /// Whether it is italic.
    pub italic: bool,
    /// Whether it has a weight axis, so that one face draws every weight.
    pub variable: bool,
}

impl fmt::Debug for Face {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let variable = if self.variable { " variable" } else { "" };
        let italic = if self.italic { " italic" } else { "" };
        write!(f, "{} {}{italic}{variable}", self.family, self.weight)
    }
}

/// What the desktop says of its own faces, as a browser reads it for the generics `ui-monospace` and `system-ui`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desktop {
    /// The family the desktop draws monospace text in, such as GNOME's `monospace-font-name`.
    pub monospace: Option<String>,
}

/// How a stack resolved on this machine: stated, so that a person or a test can see which family drew it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fallback {
    /// The stack, as the set states it.
    pub stack: Vec<String>,
    /// The name in the stack that resolved, a family or a generic, or `None` where none did and the shipped face of
    /// the stack's kind stands in.
    pub matched: Option<String>,
    /// The family drawn, as its faces name it.
    pub family: String,
    /// The names before the matched one, which the machine lacks.
    pub missing: Vec<String>,
    /// The faces it is drawn in, at most [`MAX_FACES`].
    pub faces: Vec<Face>,
}

impl fmt::Display for Fallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stack = self.stack.join(", ");
        write!(f, "{stack}: drawn in {}", self.family)?;
        match &self.matched {
            Some(name) if *name != self.family => write!(f, ", for {name}")?,
            Some(_) => {}
            None => write!(f, ", shipped, since nothing in the stack is here")?,
        }
        if !self.missing.is_empty() {
            write!(f, "; not here: {}", self.missing.join(", "))?;
        }
        Ok(())
    }
}

/// What a backend is given to draw text with: each stack resolved, and the shipped faces for letters a stack's
/// faces lack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    /// Each stack, resolved.
    pub stacks: Vec<Fallback>,
    /// Faces for letters that a stack's own lack, after them, in order.
    pub fallback: Vec<Face>,
}

impl Feed {
    /// How a stack resolved, where it is in the feed.
    pub fn get(&self, stack: &[String]) -> Option<&Fallback> {
        self.stacks.iter().find(|it| it.stack == stack)
    }
}

/// The faces a program can draw in.
pub struct Fonts {
    collection: Collection,
    /// Families read from their files by name, where the system's collection can't give them: see [`by_files`].
    named: Collection,
    /// Where the system's font files are, for [`by_files`].
    folders: Vec<PathBuf>,
    desktop: Desktop,
}

impl fmt::Debug for Fonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fonts")
            .field("desktop", &self.desktop)
            .finish_non_exhaustive()
    }
}

impl Fonts {
    /// The shipped faces alone, as on a machine with no fonts: the same on every machine, for tests.
    pub fn shipped() -> Self {
        Self::new(false, &[], Desktop::default())
    }

    /// The shipped faces, the system's, and those in each of `folders`, a person's own `fonts` folder among them;
    /// the generics as the system and `desktop` say them. A folder that doesn't exist holds no faces.
    pub fn read(folders: &[PathBuf], desktop: Desktop) -> Self {
        Self::new(true, folders, desktop)
    }

    fn new(system: bool, folders: &[PathBuf], desktop: Desktop) -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: system,
        });
        for data in [SANS, MONO] {
            collection.register_fonts(Blob::new(Arc::new(data)), None);
        }
        let existing = folders.iter().filter(|it| it.is_dir());
        collection.load_fonts_from_paths(existing);
        let named = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let folders = if system { system_folders() } else { Vec::new() };
        Self {
            collection,
            named,
            folders,
            desktop,
        }
    }

    /// Resolves a stack as CSS does: the first name the machine has a family for, a generic by what the system
    /// says of it, and else the shipped face of its kind, monospace where the stack ends in a monospace generic.
    pub fn resolve(&mut self, stack: &[String]) -> Fallback {
        for (at, name) in stack.iter().enumerate() {
            if let Some(info) = self.family_for(name) {
                return Fallback {
                    stack: stack.to_vec(),
                    matched: Some(name.clone()),
                    family: info.name().to_owned(),
                    missing: stack[..at].to_vec(),
                    faces: faces(&info),
                };
            }
        }
        let is_mono = stack
            .last()
            .is_some_and(|it| it == "monospace" || it == "ui-monospace");
        let shipped = if is_mono { MONO } else { SANS };
        let face = shipped_face(shipped);
        Fallback {
            stack: stack.to_vec(),
            matched: None,
            family: face
                .as_ref()
                .map(|it| it.family.clone())
                .unwrap_or_default(),
            missing: stack.to_vec(),
            faces: face.into_iter().collect(),
        }
    }

    /// Every stack resolved, the generics `sans-serif` and `monospace` among them so that a backend has a face for
    /// a style that names no stack, with the shipped faces after.
    pub fn feed(&mut self, stacks: impl IntoIterator<Item = Vec<String>>) -> Feed {
        let generics = ["sans-serif", "monospace"].map(|it| vec![it.to_owned()]);
        let mut all: Vec<Vec<String>> = Vec::new();
        for stack in stacks.into_iter().chain(generics) {
            if !all.contains(&stack) {
                all.push(stack);
            }
        }
        Feed {
            stacks: all.iter().map(|stack| self.resolve(stack)).collect(),
            fallback: [SANS, MONO].into_iter().filter_map(shipped_face).collect(),
        }
    }

    /// The family a name in a stack stands for here, a generic by what the system or the desktop says.
    fn family_for(&mut self, name: &str) -> Option<FamilyInfo> {
        let generic = match name {
            "ui-monospace" => {
                // Where the desktop names none, it is passed over, as a browser does without one.
                let desktop = self.desktop.monospace.clone()?;
                return self.named(&desktop);
            }
            _ => GenericFamily::parse(name),
        };
        match generic {
            Some(generic) => {
                let ids: Vec<_> = self.collection.generic_families(generic).collect();
                ids.into_iter().find_map(|id| self.collection.family(id))
            }
            None => self.named(name),
        }
    }

    /// A family by its name: from the system's collection, or else from its files.
    fn named(&mut self, name: &str) -> Option<FamilyInfo> {
        if let Some(info) = self.collection.family_by_name(name) {
            return Some(info);
        }
        if !self
            .collection
            .family_names()
            .any(|it| it.eq_ignore_ascii_case(name))
        {
            return None;
        }
        if self.named.family_by_name(name).is_none() {
            for path in by_files(&self.folders, name) {
                if let Ok(data) = std::fs::read(&path) {
                    self.named.register_fonts(Blob::new(Arc::new(data)), None);
                }
            }
        }
        self.named.family_by_name(name)
    }
}

/// The most files looked at while looking for a family's files by their names.
const MAX_LOOKED_AT: usize = 20_000;

/// The folders the system keeps fonts in, as the XDG base directories and fontconfig's defaults name them.
fn system_folders() -> Vec<PathBuf> {
    let mut all = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map_or_else(|| home.join(".local/share"), PathBuf::from);
        all.push(data.join("fonts"));
        all.push(home.join(".fonts"));
    }
    all
}

/// The font files of a family, found by their names: a file whose name, without spaces, starts with the family's,
/// such as `AdwaitaMono-Bold.ttf` for Adwaita Mono.
///
/// A workaround for fontique 0.12, which gives no family that the font configuration substitutes another before:
/// it asks fontconfig for the family's faces sorted by closeness after substitution, and stops at the first face of
/// another family, so that a person's rule putting a face first for `monospace` hides every monospace family asked
/// for by name, such as Adwaita Mono. Browsers ask fontconfig for the family itself.
fn by_files(folders: &[PathBuf], name: &str) -> Vec<PathBuf> {
    let squash = |it: &str| {
        it.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    let wanted = squash(name);
    let mut found = Vec::new();
    let mut looked = 0;
    let mut stack: Vec<PathBuf> = folders.to_vec();
    while let Some(folder) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            looked += 1;
            if looked > MAX_LOOKED_AT {
                return found;
            }
            let path = entry.path();
            if entry.file_type().is_ok_and(|it| it.is_dir()) {
                stack.push(path);
                continue;
            }
            let is_font = path.extension().is_some_and(|it| {
                let it = it.to_string_lossy().to_lowercase();
                matches!(it.as_str(), "ttf" | "otf" | "ttc" | "otc")
            });
            let stem = path.file_stem().map(|it| squash(&it.to_string_lossy()));
            let is_named = stem.is_some_and(|it| {
                it.strip_prefix(&wanted).is_some_and(|rest| {
                    // The family's own files: its name, then a style, and not a longer family's name.
                    [
                        "",
                        "regular",
                        "bold",
                        "italic",
                        "bolditalic",
                        "light",
                        "medium",
                        "semibold",
                        "thin",
                        "extralight",
                        "extrabold",
                        "black",
                        "variable",
                        "vf",
                    ]
                    .iter()
                    .any(|style| rest.starts_with(style) && rest.len() <= style.len() + 12)
                })
            });
            if is_font && is_named {
                found.push(path);
            }
        }
    }
    found
}

/// The face of a shipped font's bytes.
fn shipped_face(data: &'static [u8]) -> Option<Face> {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    let families = collection.register_fonts(Blob::new(Arc::new(data)), None);
    let (id, fonts) = families.into_iter().next()?;
    let family = collection.family_name(id)?.to_owned();
    fonts.first().and_then(|font| face(&family, font))
}

/// The faces of a family a style can ask for: the closest to regular and to bold, upright and italic, of normal
/// width, as CSS's font matching picks them; one variable face draws every weight.
fn faces(info: &FamilyInfo) -> Vec<Face> {
    let fonts = info.fonts();
    let normal: Vec<&FontInfo> = {
        let wide = fonts.iter().filter(|it| it.width() == FontWidth::NORMAL);
        let wide: Vec<_> = wide.collect();
        if wide.is_empty() {
            fonts.iter().collect()
        } else {
            wide
        }
    };
    let mut chosen: Vec<&FontInfo> = Vec::new();
    for italic in [false, true] {
        let styled = normal.iter().filter(|it| is_italic(it) == italic);
        let styled: Vec<&FontInfo> = styled.copied().collect();
        for wanted in [400.0_f32, 700.0] {
            let best = styled.iter().min_by(|a, b| {
                let off =
                    |it: &FontInfo| distance(it.weight().value(), wanted, it.has_weight_axis());
                off(a).total_cmp(&off(b))
            });
            if let Some(best) = best
                && !chosen.iter().any(|it| std::ptr::eq(*it, *best))
            {
                chosen.push(best);
            }
        }
    }
    chosen.truncate(MAX_FACES);
    let name = info.name();
    chosen
        .into_iter()
        .filter_map(|font| face(name, font))
        .collect()
}

/// How far a face's weight is from the one wanted, as CSS's matching ranks it: a variable face is at no distance,
/// and for a regular weight a lighter one is nearer than a heavier, for a bold one the heavier.
fn distance(weight: f32, wanted: f32, variable: bool) -> f32 {
    if variable {
        return 0.0;
    }
    let off = weight - wanted;
    let is_wrong_way = if wanted <= 500.0 {
        off > 0.0
    } else {
        off < 0.0
    };
    off.abs() + if is_wrong_way { 1000.0 } else { 0.0 }
}

fn is_italic(font: &FontInfo) -> bool {
    !matches!(font.style(), FontStyle::Normal)
}

/// A face loaded, or `None` for one that can't be read or is over [`MAX_FACE_BYTES`].
fn face(family: &str, font: &FontInfo) -> Option<Face> {
    let blob = font.load(None)?;
    let bytes: &[u8] = blob.as_ref();
    if bytes.len() > MAX_FACE_BYTES {
        return None;
    }
    let weight = font.weight().value().round().clamp(100.0, 900.0) as u16;
    Some(Face {
        family: family.to_owned(),
        data: Arc::from(bytes),
        index: font.index(),
        weight,
        italic: is_italic(font),
        variable: font.has_weight_axis(),
    })
}
