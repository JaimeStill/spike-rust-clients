//! Where the text's fonts come from: the faces the composition root hands over, each stack resolved by the catalog,
//! then the system's for letters they lack (eframe's provider).
//!
//! egui names a family and draws it in a list of faces, without choosing among them by weight. So each stack is two
//! of egui's families: its regular face, and its bold where the family has a face of its own for it. A face with a
//! weight axis draws every weight, by egui's variation coordinates.

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, Id};
use native_catalog::{Face, Feed};
use native_toolkit::Style;
use std::collections::HashMap;
use std::sync::Arc;

/// One stack, as egui's families.
#[derive(Clone, Debug)]
struct Entry {
    regular: FontFamily,
    /// Its own bold face, where it has one and no weight axis.
    bold: Option<FontFamily>,
    /// Whether its regular face has a weight axis.
    variable: bool,
}

/// What is known of each of egui's families: the family of its first face, and that face's weight.
#[derive(Clone, Debug, Default)]
pub(crate) struct Families {
    by_stack: HashMap<Vec<String>, Entry>,
    /// Each family a face was given for, by its name in lower case.
    by_family: HashMap<String, Entry>,
    sans: Option<Entry>,
    mono: Option<Entry>,
    faces: HashMap<String, (String, u16)>,
}

impl Families {
    /// The font a style asks for: egui's family for its stack; where the stack wasn't handed over, for the first
    /// family it names that a face was given for, as CSS falls back along it, or else for the generic of its kind;
    /// and the weight axis's place for a face that has one.
    pub(crate) fn font(&self, style: &Style) -> (FontFamily, VariationCoords) {
        let names: Vec<String> = style
            .family
            .names()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let named = || {
            let mut names = names.iter();
            names.find_map(|it| self.by_family.get(&it.to_lowercase()))
        };
        let entry = self.by_stack.get(&names).or_else(named).or_else(|| {
            if style.family.is_monospace() {
                self.mono.as_ref()
            } else {
                self.sans.as_ref()
            }
        });
        let Some(entry) = entry else {
            let family = if style.family.is_monospace() {
                FontFamily::Monospace
            } else {
                FontFamily::Proportional
            };
            return (family, VariationCoords::default());
        };
        let weight = style.weight;
        match &entry.bold {
            Some(bold) if weight.is_bold() => (bold.clone(), VariationCoords::default()),
            _ if entry.variable => (
                entry.regular.clone(),
                VariationCoords::new([("wght", f32::from(weight.get()))]),
            ),
            _ => (entry.regular.clone(), VariationCoords::default()),
        }
    }

    /// The family of the face egui draws a family's letters in, and that face's weight.
    #[cfg(feature = "testing")]
    pub(crate) fn face(&self, family: &FontFamily) -> Option<&(String, u16)> {
        match family {
            FontFamily::Name(name) => self.faces.get(name.as_ref()),
            _ => None,
        }
    }
}

const KEY: &str = "native-egui fonts";

/// Installs the faces of a feed, and keeps what each of egui's families stands for.
pub(crate) fn install(ctx: &Context, feed: &Feed) {
    let mut fonts = FontDefinitions::empty();
    let mut families = Families::default();
    let add = |fonts: &mut FontDefinitions, face: &Face| {
        let name = format!("{} {} {}", face.family, face.weight, face.index);
        if !fonts.font_data.contains_key(&name) {
            let mut data = FontData::from_owned(face.data.to_vec());
            data.index = face.index;
            fonts.font_data.insert(name.clone(), Arc::new(data));
        }
        name
    };
    let fallback: Vec<String> = feed
        .fallback
        .iter()
        .map(|face| add(&mut fonts, face))
        .collect();
    // Each stack, then each fallback face as a family of its own, so that a stack not handed over finds it by name.
    let stacks = feed
        .stacks
        .iter()
        .map(|it| (it.stack.clone(), &it.family, &it.faces[..]));
    let alone = feed.fallback.iter().map(|it| {
        (
            vec![it.family.clone()],
            &it.family,
            std::slice::from_ref(it),
        )
    });
    let all: Vec<(Vec<String>, &String, &[Face])> = stacks.chain(alone).collect();
    for (at, (stack, drawn, faces)) in all.into_iter().enumerate() {
        let upright: Vec<&Face> = faces.iter().filter(|it| !it.italic).collect();
        let Some(regular) = upright.iter().min_by_key(|it| it.weight.abs_diff(400)) else {
            continue;
        };
        let bold = upright
            .iter()
            .filter(|it| !it.variable && it.weight >= 600)
            .min_by_key(|it| it.weight.abs_diff(700));
        let mut family = |face: &Face, suffix: &str| {
            let name: Arc<str> = format!("stack {at}{suffix}").into();
            let first = add(&mut fonts, face);
            let rest = fallback.iter().filter(|it| **it != first).cloned();
            let list: Vec<String> = std::iter::once(first.clone()).chain(rest).collect();
            fonts.families.insert(FontFamily::Name(name.clone()), list);
            families
                .faces
                .insert(name.to_string(), (face.family.clone(), face.weight));
            FontFamily::Name(name)
        };
        let entry = Entry {
            regular: family(regular, ""),
            bold: bold.map(|face| family(face, " bold")),
            variable: regular.variable,
        };
        match stack.as_slice() {
            [only] if only == "sans-serif" => families.sans = Some(entry.clone()),
            [only] if only == "monospace" => families.mono = Some(entry.clone()),
            _ => {}
        }
        families
            .by_family
            .entry(drawn.to_lowercase())
            .or_insert_with(|| entry.clone());
        families.by_stack.entry(stack).or_insert(entry);
    }
    // egui's own two families, for its own text, such as a field's, where a style isn't asked.
    for (own, entry) in [
        (FontFamily::Proportional, &families.sans),
        (FontFamily::Monospace, &families.mono),
    ] {
        let first = entry
            .as_ref()
            .and_then(|it| fonts.families.get(&it.regular).cloned());
        fonts
            .families
            .insert(own, first.unwrap_or_else(|| fallback.clone()));
    }
    ctx.set_fonts(fonts);
    ctx.data_mut(|data| data.insert_temp(Id::unique(KEY), Arc::new(families)));
}

/// What each of egui's families stands for, as [`install`] left it.
pub(crate) fn families(ctx: &Context) -> Arc<Families> {
    ctx.data(|data| data.get_temp(Id::unique(KEY)))
        .unwrap_or_default()
}
