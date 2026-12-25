//! The one place that names the decoder, `hayro`. It runs in the child process alone: see `docs/decisions/0016-pdf.md`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use hayro::hayro_interpret::font::FontQuery;
use hayro::hayro_interpret::hayro_cmap::CidFamily;
use hayro::hayro_interpret::{InterpreterSettings, TransformExt as _};
use hayro::hayro_syntax::page::Page;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};

use crate::{Error, MOST_PAGES, Size};

/// How wide and high the file states each page to be.
pub(crate) fn sizes(file: Vec<u8>) -> Result<Vec<(f32, f32)>, Error> {
    let pdf = open(file)?;
    let pages = pdf.pages();
    if pages.len() > MOST_PAGES {
        return Err(Error::TooMany(pages.len()));
    }
    if pages.is_empty() {
        return Err(Error::Damaged);
    }
    Ok(pages.iter().map(Page::render_dimensions).collect())
}

/// A page's pixels, with how large it came out and whether letters may be missing.
pub(crate) struct Rendered {
    pub(crate) size: (u32, u32),
    pub(crate) lacks_letters: bool,
    pub(crate) pixels: Vec<u8>,
}

/// The page of this number, `wide` pixels wide or as [`Size::pixels`] has it.
pub(crate) fn draw(file: Vec<u8>, index: usize, wide: u32) -> Result<Rendered, Error> {
    let pdf = open(file)?;
    let page = pdf.pages().get(index).ok_or(Error::NoPage(index))?;
    let (wide_of_itself, high_of_itself) = page.render_dimensions();
    let size = Size::stated(wide_of_itself, high_of_itself);
    if !size.is_known() {
        return Err(Error::Shapeless);
    }
    let (across, down) = size.pixels(wide);
    let side = |it: u32| u16::try_from(it).map_err(|_| Error::Shapeless);
    let (columns, rows) = (side(across)?, side(down)?);
    let scale = Affine::scale_non_uniform(
        f64::from(across) / f64::from(size.wide()),
        f64::from(down) / f64::from(size.high()),
    );
    let (interpreter, lacks_letters) = settings();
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
    Ok(Rendered {
        size: (across, down),
        lacks_letters: lacks_letters.load(Ordering::Relaxed),
        pixels: pixels.data_as_u8_slice().to_vec(),
    })
}

/// The decoder's own settings, and whether it was asked for a font that it hasn't: the ones built into it have no
/// Chinese, Japanese or Korean letters, and it leaves those out without a word.
fn settings() -> (InterpreterSettings, Arc<AtomicBool>) {
    let lacks_letters = Arc::new(AtomicBool::new(false));
    let mut settings = InterpreterSettings::default();
    let (note, resolve) = (Arc::clone(&lacks_letters), settings.font_resolver);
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
            note.store(true, Ordering::Relaxed);
        }
        resolve(query)
    });
    (settings, lacks_letters)
}

fn open(file: Vec<u8>) -> Result<Pdf, Error> {
    Pdf::new(file).map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Error::Locked,
        LoadPdfError::Decryption(DecryptionError::UnsupportedAlgorithm) => Error::UnknownLock,
        LoadPdfError::Decryption(DecryptionError::InvalidEncryption) | LoadPdfError::Invalid => {
            Error::Damaged
        }
    })
}
