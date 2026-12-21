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
use std::path::{Path, PathBuf};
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
/// Latin family, and than the CJK faces of Noto, 20 MiB. A file of the folders this reads is measured before it is
/// opened, and one larger is passed over unread; a face of the system's collection larger is passed over once loaded.
pub const MAX_FACE_BYTES: usize = 32 << 20;

/// The most font files read from one of a person's or the app's own font folders, the first by name; the rest are
/// passed over, and that is said.
pub const MAX_FOLDER_FILES: usize = 256;

/// The most bytes of font files read from one folder, all its files together, so that a folder of large faces can't
/// fill memory: the files after it are passed over, and said so.
pub const MAX_FOLDER_BYTES: usize = 128 << 20;

/// The most entries looked at in a walk of font folders: a person's or the app's own folder, read whole, or the
/// system's, looked through for a family's files by their names. Once reached, the walk stops, and that is said.
pub const MAX_LOOKED_AT: usize = 20_000;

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
    /// What was passed over while reading the faces, a sentence each: a file that isn't a regular file or is too
    /// large, a folder past its limit, a walk stopped at its limit.
    pub notes: Vec<String>,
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
    notes: Vec<String>,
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
        let mut notes = Vec::new();
        for folder in folders.iter().filter(|it| it.is_dir()) {
            for data in read_folder(folder, MAX_FOLDER_FILES, MAX_LOOKED_AT, &mut notes) {
                collection.register_fonts(Blob::new(Arc::new(data)), None);
            }
        }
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
            notes,
        }
    }

    /// What was passed over while reading the faces, a sentence each.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Resolves a stack as CSS does: the first name the machine has a family for, a generic by what the system
    /// says of it, and else the shipped face of its kind, monospace where the stack ends in a monospace generic.
    pub fn resolve(&mut self, stack: &[String]) -> Fallback {
        along(stack, |name| {
            let info = self.family_for(name)?;
            Some((info.name().to_owned(), faces(&info)))
        })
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
            notes: self.notes.clone(),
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
            let (paths, is_whole) = by_files(&self.folders, name, MAX_LOOKED_AT);
            if !is_whole {
                self.notes.push(format!(
                    "looking for {name}'s files stopped after {MAX_LOOKED_AT} entries of the font folders"
                ));
            }
            for path in paths {
                match read_face(&path) {
                    Ok(data) => {
                        self.named.register_fonts(Blob::new(Arc::new(data)), None);
                    }
                    Err(note) => self.notes.push(note),
                }
            }
        }
        self.named.family_by_name(name)
    }
}

/// Resolves a stack with `family`, which gives the family a name stands for here and its faces: the first whose
/// faces load, so that a family none of whose faces can be read is passed over as one the machine lacks.
fn along(
    stack: &[String],
    mut family: impl FnMut(&str) -> Option<(String, Vec<Face>)>,
) -> Fallback {
    for (at, name) in stack.iter().enumerate() {
        let Some((drawn, faces)) = family(name) else {
            continue;
        };
        if faces.is_empty() {
            continue;
        }
        return Fallback {
            stack: stack.to_vec(),
            matched: Some(name.clone()),
            family: drawn,
            missing: stack[..at].to_vec(),
            faces,
        };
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

/// The bytes of a font file, or why it is passed over: only a regular file is opened, so that a pipe or a device
/// can't stall the reading, and only one of at most [`MAX_FACE_BYTES`], measured before it is opened.
fn read_face(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    // A file is named by its own name alone, never its path, which would carry the person's home into a log.
    let shown = shown(path);
    let too_large =
        || format!("{shown}: passed over, since it is larger than {MAX_FACE_BYTES} bytes");
    let meta = std::fs::metadata(path).map_err(|it| format!("{shown}: passed over: {it}"))?;
    if !meta.is_file() {
        return Err(format!(
            "{shown}: passed over, since it isn't a regular file"
        ));
    }
    if meta.len() > MAX_FACE_BYTES as u64 {
        return Err(too_large());
    }
    let file = std::fs::File::open(path).map_err(|it| format!("{shown}: passed over: {it}"))?;
    let mut data = Vec::new();
    // A file that grows after it was measured is still read no further than the limit.
    file.take(MAX_FACE_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|it| format!("{shown}: passed over: {it}"))?;
    if data.len() > MAX_FACE_BYTES {
        return Err(format!(
            "{shown}: passed over, since it grew while it was read"
        ));
    }
    Ok(data)
}

/// A file or folder's own name, for a note.
fn shown(path: &Path) -> String {
    path.file_name().map_or_else(
        || "a font folder".to_owned(),
        |it| it.to_string_lossy().into_owned(),
    )
}

fn is_font_file(path: &Path) -> bool {
    path.extension().is_some_and(|it| {
        let it = it.to_string_lossy().to_lowercase();
        matches!(it.as_str(), "ttf" | "otf" | "ttc" | "otc")
    })
}

/// The font files of one folder and the folders in it, at most `most` of them, the first by name, found among at
/// most `looking` entries, each read by [`read_face`]; what is passed over is said in `notes`.
fn read_folder(
    folder: &Path,
    most: usize,
    looking: usize,
    notes: &mut Vec<String>,
) -> Vec<Vec<u8>> {
    let mut paths = Vec::new();
    let mut looked = 0;
    let mut stack = vec![folder.to_path_buf()];
    'walk: while let Some(inner) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&inner) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            looked += 1;
            if looked > looking {
                notes.push(format!(
                    "{}: only the first {looking} entries are looked at",
                    shown(folder)
                ));
                break 'walk;
            }
            let path = entry.path();
            // A link to a folder isn't followed, so that a loop of links can't hold the walk.
            if entry.file_type().is_ok_and(|it| it.is_dir()) {
                stack.push(path);
            } else if is_font_file(&path) {
                paths.push(path);
            }
        }
    }
    paths.sort();
    if paths.len() > most {
        notes.push(format!(
            "{}: only the first {most} of its {} font files are read",
            shown(folder),
            paths.len()
        ));
        paths.truncate(most);
    }
    let mut all = Vec::new();
    let mut read = 0;
    for path in paths {
        match read_face(&path) {
            Ok(data) if read + data.len() > MAX_FOLDER_BYTES => {
                notes.push(format!(
                    "{}: passed over, since the folder's fonts would come to more than {MAX_FOLDER_BYTES} bytes",
                    shown(&path)
                ));
            }
            Ok(data) => {
                read += data.len();
                all.push(data);
            }
            Err(note) => notes.push(note),
        }
    }
    all
}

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
///
/// It looks at no more than `most` entries, and says whether it looked at them all.
fn by_files(folders: &[PathBuf], name: &str, most: usize) -> (Vec<PathBuf>, bool) {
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
            if looked > most {
                return (found, false);
            }
            let path = entry.path();
            if entry.file_type().is_ok_and(|it| it.is_dir()) {
                stack.push(path);
                continue;
            }
            let is_font = is_font_file(&path);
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
    (found, true)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(names: &[&str]) -> Vec<String> {
        names.iter().map(|it| (*it).to_owned()).collect()
    }

    #[test]
    fn a_family_none_of_whose_faces_load_is_passed_over_for_the_next_in_the_stack() {
        let good = shipped_face(MONO).into_iter().collect::<Vec<_>>();
        let fallback = along(&stack(&["Broken", "Good"]), |name| match name {
            "Broken" => Some(("Broken".to_owned(), Vec::new())),
            "Good" => Some(("Good".to_owned(), good.clone())),
            _ => None,
        });
        assert_eq!(fallback.family, "Good", "{fallback}");
        assert_eq!(fallback.missing, stack(&["Broken"]));
    }

    #[test]
    fn looking_for_a_family_s_files_stops_at_its_limit_and_says_so() {
        let shipped = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fonts");
        let (found, is_whole) = by_files(std::slice::from_ref(&shipped), "Inter", 1_000);
        assert!(is_whole);
        assert_eq!(found.len(), 1, "{found:?}");
        let (_, is_whole) = by_files(&[shipped], "Inter", 1);
        assert!(!is_whole);
    }
}
