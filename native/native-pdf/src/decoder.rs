//! What the decoder, `hayro`, is asked. This and `damage` alone name it. It runs in the child process alone: see `docs/decisions/0016-pdf.md`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hayro::hayro_interpret::font::FontQuery;
use hayro::hayro_interpret::hayro_cmap::CidFamily;
use hayro::hayro_interpret::{InterpreterSettings, InterpreterWarning, TransformExt as _};
use hayro::hayro_syntax::object::Dict;
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};

use crate::{Ask, Error, MOST_PAGES, Size, damage};

/// How wide and high the file states each page to be, and whether the file is damaged.
///
/// The decoder mends what it can and says nothing of it, so this looks for itself: whether the file ends as one does, and
/// whether as many pages were found as it counts.
pub(crate) fn sizes(file: Vec<u8>) -> Result<(Vec<(f32, f32)>, bool), Error> {
    let is_whole = damage::ends_whole(&file);
    let pdf = open(file)?;
    let pages = pdf.pages();
    if pages.len() > MOST_PAGES {
        return Err(Error::TooMany(pages.len()));
    }
    if pages.is_empty() {
        return Err(Error::Damaged);
    }
    let xref = pdf.xref();
    let catalog = xref.get::<Dict<'_>>(xref.root_id());
    let counted = catalog.and_then(|it| it.get::<Dict<'_>>("Pages")?.get::<u32>("Count"));
    let is_short = counted.is_some_and(|it| it as usize > pages.len());
    let sizes = pages.iter().map(Page::render_dimensions).collect();
    Ok((sizes, !is_whole || is_short))
}

/// A page's pixels, and whether letters may be missing.
pub(crate) struct Rendered {
    pub(crate) lacks_letters: bool,
    pub(crate) pixels: Vec<u8>,
}

/// The page, with exactly the pixels that are asked for.
pub(crate) fn draw(file: Vec<u8>, ask: Ask) -> Result<Rendered, Error> {
    let pdf = open(file)?;
    let page = pdf.pages().get(ask.index).ok_or(Error::NoPage(ask.index))?;
    let (wide_of_itself, high_of_itself) = page.render_dimensions();
    let size = Size::stated(wide_of_itself, high_of_itself);
    if !size.is_known() {
        return Err(Error::Shapeless);
    }
    let (across, down) = ask.pixels;
    let side = |it: u32| u16::try_from(it).map_err(|_| Error::Shapeless);
    let (columns, rows) = (side(across)?, side(down)?);
    let scale = Affine::scale_non_uniform(
        f64::from(across) / f64::from(size.wide()),
        f64::from(down) / f64::from(size.high()),
    );
    let (interpreter, found) = settings();
    let mut context = RenderContext::new(columns, rows);
    render_into(
        page,
        &RenderCache::new(),
        &interpreter,
        &RenderSettings::default(),
        &mut context,
        scale * page.initial_transform(true).to_kurbo(),
    );
    context.flush();
    let mut pixels = Pixmap::new(columns, rows);
    let settings = RasterizerSettings {
        target_init: TargetInit::Clear(WHITE),
        ..RasterizerSettings::default()
    };
    context.render_with(&mut pixels, &mut Resources::default(), settings);
    let pixels = pixels.data_as_u8_slice().to_vec();
    let is_white = pixels.iter().all(|it| *it == 255);
    if is_white && (found.lost_picture.load(Ordering::Relaxed) || damage::is_lost(page)) {
        return Err(Error::Unreadable);
    }
    Ok(Rendered {
        lacks_letters: found.lacks_letters.load(Ordering::Relaxed),
        pixels,
    })
}

/// What the decoder leaves out of a page without a word.
#[derive(Default)]
struct Found {
    /// It was asked for a font that it hasn't: the ones built into it have no Chinese, Japanese or Korean letters.
    lacks_letters: AtomicBool,
    /// A picture couldn't be read.
    lost_picture: AtomicBool,
}

/// The decoder's own settings, and what it finds by them.
fn settings() -> (InterpreterSettings, Arc<Found>) {
    let found = Arc::new(Found::default());
    let mut settings = InterpreterSettings::default();
    let note = Arc::clone(&found);
    settings.warning_sink = Arc::new(move |warning| {
        if matches!(warning, InterpreterWarning::ImageDecodeFailure) {
            note.lost_picture.store(true, Ordering::Relaxed);
        }
    });
    let (note, resolve) = (Arc::clone(&found), settings.font_resolver);
    settings.font_resolver = Arc::new(move |query| {
        if let FontQuery::Fallback(font) = query
            && let Some(letters) = &font.character_collection
            && matches!(
                letters.family,
                CidFamily::AdobeJapan1
                    | CidFamily::AdobeGB1
                    | CidFamily::AdobeCNS1
                    | CidFamily::AdobeKorea1
            )
        {
            note.lacks_letters.store(true, Ordering::Relaxed);
        }
        resolve(query)
    });
    (settings, found)
}

fn open(file: Vec<u8>) -> Result<Pdf, Error> {
    Pdf::new(file).map_err(|error| match error {
        // It opens by a password, or in a way that isn't known here. Neither can be given.
        LoadPdfError::Decryption(
            DecryptionError::PasswordProtected | DecryptionError::UnsupportedAlgorithm,
        ) => Error::Locked,
        LoadPdfError::Decryption(DecryptionError::InvalidEncryption) | LoadPdfError::Invalid => {
            Error::Damaged
        }
    })
}
