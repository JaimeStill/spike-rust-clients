//! The one place that names the decoder, `hayro`. It runs in the child process alone: see `docs/decisions/0016-pdf.md`.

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

/// The page of this number, `wide` pixels wide or as [`Size::pixels`] has it, with how large it came out.
pub(crate) fn draw(file: Vec<u8>, index: usize, wide: u32) -> Result<((u32, u32), Vec<u8>), Error> {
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
    let mut context = RenderContext::new(columns, rows);
    render_into(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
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
    Ok(((across, down), pixels.data_as_u8_slice().to_vec()))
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
