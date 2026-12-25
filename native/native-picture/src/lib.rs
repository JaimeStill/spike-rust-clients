//! Pictures that came from elsewhere, decoded within a stated memory.
//!
//! # Purpose
//!
//! It turns the bytes of a PNG, a JPEG, a GIF, or a WebP into pixels, and nothing else: a foundation (layer 1 of
//! `docs/layers.md`), with no input or output. What the bytes are is told by the bytes, never by a name or a media type.
//!
//! # Owns, derives, keeps
//!
//! It owns the limits. It derives a [`Picture`] from bytes, turned as its Exif says, and keeps nothing.
//!
//! # Queries, commands, events, reactors
//!
//! One query: [`read`], or [`read_while`] for whoever may stop waiting for it. It takes as long as the picture is
//! large, so it is run off the thread that draws.
//!
//! # Lets through
//!
//! Nothing: neither decoder's types are in its interface.
//!
//! # Limits
//!
//! - **What it takes:** a picture of [`MOST`] pixels, told from its head before memory is taken for it. Decoding takes at
//!   the most twelve bytes for each, 480 MB, and lets go of all but the picture.
//! - **What it gives:** a picture of [`KEPT`] pixels at the most, 64 MB, a larger one made smaller, and a third as much
//!   again for the smaller ones made from it. Of one that is a single pixel across they take as much again as it does.
//! - **What it doesn't do:** it shows the first frame of one that moves, and takes its colors to be sRGB, whatever
//!   profile is in it.
//!
//! No decoder here runs unsafe code of its own on what comes in. The checksums beneath PNG do, in
//! `simd-adler32` and `crc32fast`: see `docs/decisions/0011-pictures.md`.

use std::fmt;
use std::io::{self, BufRead, Cursor, Read, Seek, SeekFrom};
use std::sync::Arc;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage, imageops};
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// The most pixels of a picture that is decoded: more than a camera's usual 12 or 24 million.
pub const MOST: u64 = 40_000_000;
/// The most pixels of a picture that is given: more than twice what a 4K screen has.
pub const KEPT: u64 = 16_000_000;
/// The most bytes a pixel takes as it is decoded: four channels of 16 bits.
const DEEP: u64 = 8;
/// How often a JPEG may go over its pixels: one that comes in steps needs about ten.
const SCANS: usize = 64;

/// The longest side of the smallest [`Level`].
const LEAST: u32 = 256;

/// A picture, ready to paint: at its own size, then at half of the one before, down to a small one. A painter takes
/// the smallest that is as large as the place it fills, so that no pixel of the picture is passed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    size: (u32, u32),
    levels: Vec<Level>,
}

/// A picture at one size.
#[derive(Clone, PartialEq, Eq)]
pub struct Level {
    size: (u32, u32),
    pixels: Arc<[u8]>,
}

impl fmt::Debug for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Level({} x {})", self.size.0, self.size.1)
    }
}

impl Picture {
    /// How many pixels it is wide and high of itself, which may be more than it is given with.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// It at each size, the largest first. There is always one.
    pub fn levels(&self) -> &[Level] {
        &self.levels
    }
}

impl Level {
    /// How many pixels it is wide and high.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Its pixels, each row from the left and the top one first: red, green, blue, each multiplied by how opaque the
    /// pixel is, and that.
    pub fn pixels(&self) -> &Arc<[u8]> {
        &self.pixels
    }
}

/// Why there is no picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// It is none that this reads.
    Unknown,
    /// It has more pixels than [`MOST`]: this many across and down.
    TooLarge(u32, u32),
    /// It can't be decoded, for this reason.
    Damaged(String),
    /// It wasn't wanted any more before it was done.
    Unwanted,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown => f.write_str("it is no PNG, JPEG, GIF, or WebP"),
            Self::TooLarge(wide, high) => {
                let most = MOST / 1_000_000;
                write!(
                    f,
                    "it is {wide} by {high} pixels, more than the {most} million that are shown"
                )
            }
            Self::Damaged(why) => write!(f, "it can't be decoded: {why}"),
            Self::Unwanted => f.write_str("it wasn't wanted any more"),
        }
    }
}

impl std::error::Error for Error {}

/// The bytes of a picture as a decoder is fed them: a little at a time, and none once the picture isn't wanted, which
/// is the only way to stop a decoder that is under way.
struct Fed<'a, F> {
    bytes: Cursor<&'a [u8]>,
    is_wanted: &'a F,
    /// How many more there are before it is asked again.
    piece: usize,
}

/// How many bytes a decoder is given before it is asked again whether the picture is wanted.
const PIECE: usize = 16 << 10;

impl<F: Fn() -> bool> BufRead for Fed<'_, F> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.piece == 0 {
            if !(self.is_wanted)() {
                return Err(io::Error::other(Error::Unwanted));
            }
            self.piece = PIECE;
        }
        let rest = self.bytes.fill_buf()?;
        Ok(&rest[..rest.len().min(self.piece)])
    }

    fn consume(&mut self, amount: usize) {
        self.piece = self.piece.saturating_sub(amount);
        self.bytes.consume(amount);
    }
}

impl<F: Fn() -> bool> Read for Fed<'_, F> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let count = self.fill_buf()?.read(into)?;
        self.consume(count);
        Ok(count)
    }
}

impl<F> Seek for Fed<'_, F> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.bytes.seek(to)
    }
}

/// The picture in `bytes`.
pub fn read(bytes: &[u8]) -> Result<Picture, Error> {
    read_while(bytes, || true)
}

/// The picture in `bytes`, for as long as `is_wanted` says that it is: it is asked before each piece of the bytes that a
/// decoder takes, and between the steps after. Once it isn't, this ends with [`Error::Unwanted`]. `is_wanted` has
/// to stay false once it is false: a decoder can take one refusal for the end of the file, and go on.
pub fn read_while(bytes: &[u8], is_wanted: impl Fn() -> bool) -> Result<Picture, Error> {
    let go_on = || is_wanted().then_some(()).ok_or(Error::Unwanted);
    let fed = Fed {
        bytes: Cursor::new(bytes),
        is_wanted: &is_wanted,
        piece: 0,
    };
    let format = image::guess_format(bytes).map_err(|_| Error::Unknown)?;
    let picture = match format {
        ImageFormat::Jpeg => jpeg(fed),
        ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP => other(fed, format),
        _ => return Err(Error::Unknown),
    };
    // A decoder says why it stopped in words of its own, or takes what it has for all there is.
    go_on()?;
    let mut picture = picture?;
    for pixel in picture.pixels_mut() {
        let [red, green, blue, opacity] = pixel.0;
        if opacity < u8::MAX {
            let part = |it: u8| ((u16::from(it) * u16::from(opacity) + 127) / 255) as u8;
            pixel.0 = [part(red), part(green), part(blue), opacity];
        }
    }
    let size = picture.dimensions();
    let (wide, high) = kept_at(size);
    if (wide, high) != size {
        go_on()?;
        picture = imageops::thumbnail(&picture, wide, high);
    }
    let mut levels = Vec::new();
    loop {
        go_on()?;
        let size = picture.dimensions();
        let smaller =
            (size.0.max(size.1) > LEAST).then(|| [size.0, size.1].map(|side| (side / 2).max(1)));
        let next = smaller.map(|[wide, high]| imageops::thumbnail(&picture, wide, high));
        let pixels = picture.into_raw().into();
        levels.push(Level { size, pixels });
        let Some(next) = next else { break };
        picture = next;
    }
    Ok(Picture { size, levels })
}

/// The size at which a picture is kept: its own, or one of the same shape with [`KEPT`] pixels at the most. A side is one
/// pixel at the least, and then the other has all of the room.
fn kept_at((wide, high): (u32, u32)) -> (u32, u32) {
    let all = u64::from(wide) * u64::from(high);
    if all <= KEPT {
        return (wide, high);
    }
    let part = (KEPT as f64 / all as f64).sqrt();
    let smaller = |side: u32| (f64::from(side) * part) as u32;
    let short = smaller(wide.min(high)).max(1);
    let room = u32::try_from(KEPT / u64::from(short)).unwrap_or(u32::MAX);
    let long = smaller(wide.max(high)).min(room);
    if wide < high {
        (short, long)
    } else {
        (long, short)
    }
}

/// Refuses a picture by what its head says of it, before there is memory for it.
fn admit(wide: u32, high: u32) -> Result<(), Error> {
    if u64::from(wide) * u64::from(high) > MOST {
        return Err(Error::TooLarge(wide, high));
    }
    if wide == 0 || high == 0 {
        return Err(Error::Damaged("it has no pixels".to_owned()));
    }
    Ok(())
}

fn damaged(why: impl fmt::Display) -> Error {
    Error::Damaged(why.to_string())
}

/// Turned as a camera noted that it was held, as a browser shows it.
fn turned(picture: DynamicImage, way: Orientation) -> RgbaImage {
    let mut picture = picture;
    picture.apply_orientation(way);
    picture.into_rgba8()
}

fn other(bytes: impl BufRead + Seek, format: ImageFormat) -> Result<RgbaImage, Error> {
    let mut reader = ImageReader::with_format(bytes, format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST * DEEP);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(damaged)?;
    let (wide, high) = decoder.dimensions();
    admit(wide, high)?;
    let way = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let picture = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    Ok(turned(picture, way))
}

fn jpeg(bytes: impl BufRead + Seek) -> Result<RgbaImage, Error> {
    let side = usize::from(u16::MAX);
    let options = DecoderOptions::default()
        .set_use_unsafe(false)
        .set_strict_mode(false)
        .set_max_width(side)
        .set_max_height(side)
        .jpeg_set_max_scans(SCANS)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    // The routines are built where another crate turns them on, as `hayro` does in the app and these tests' encoder does.
    debug_assert!(!options.use_avx2() && !options.use_neon());
    let mut decoder = JpegDecoder::new_with_options(bytes, options);
    decoder.decode_headers().map_err(damaged)?;
    let sides = decoder.dimensions().unwrap_or_default();
    let [wide, high] = [sides.0, sides.1].map(|it| u32::try_from(it).unwrap_or(u32::MAX));
    admit(wide, high)?;
    let way = decoder
        .exif()
        .and_then(|it| Orientation::from_exif_chunk(it));
    let pixels = decoder.decode().map_err(damaged)?;
    let picture = RgbaImage::from_raw(wide, high, pixels);
    let picture = picture.ok_or_else(|| damaged("its pixels are not all there"))?;
    Ok(turned(
        picture.into(),
        way.unwrap_or(Orientation::NoTransforms),
    ))
}
