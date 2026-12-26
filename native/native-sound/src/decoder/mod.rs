//! [`Decoder`]: a sound file as samples, by `symphonia` and `ropus`, which no other module names.

mod books;
mod bounded;
mod codec;
mod mix;
mod opus;
mod start;

use std::fmt;
use std::fs::File;
use std::io::{ErrorKind, Read as _, Seek as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::Duration;

use symphonia::core::errors::{Error, SeekErrorKind};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::well_known::{FORMAT_ID_ISOMP4, FORMAT_ID_MKV};
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo, Track, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Time, TimeBase};

use crate::feed::within;
use crate::{Fault, LONGEST, Piece, Read, SLOWEST, Shape, Source};
use bounded::{Allowance, Bounded};
use codec::Codec;

pub use start::is_aac_in;

/// How much of the file one piece of work may read: opening it, or its next packet. A packet's memory is bounded by it too,
/// since what is read of one grows with what the file has.
const READ_AT_ONCE: u64 = 64 << 20;
/// How many packets one [`Source::read`] goes through before it says [`Read::Later`], such as those of a film's picture.
const PACKETS_AT_ONCE: usize = 64;
/// How many times in a row the file may fail to give a sample before the file counts as damaged.
const MOST_FAILED: usize = 1_000;
/// How long before a place the decoding begins that is to sound right there: Opus asks for 80 ms, and a frame of MP3 may
/// lean on some ten before it.
const EARLY: Duration = Duration::from_millis(400);
/// The longest that a file may say it is. One that says more is taken to say nothing.
const LONGEST_TOLD: Duration = Duration::from_secs(1_000 * 3_600);

/// The sound of a file, piece by piece: MP3, FLAC, WAV, Vorbis and Opus, by themselves or in Ogg, Matroska, WebM or MP4.
pub struct Decoder {
    shape: Shape,
    length: Option<Duration>,
    codec_name: &'static str,
    has_picture: bool,
    /// `None` once it failed: a decoder that panicked holds nothing that can be relied on.
    file: Option<Opened>,
    number: u32,
}

impl fmt::Debug for Decoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decoder")
            .field("shape", &self.shape)
            .field("length", &self.length)
            .field("codec", &self.codec_name)
            .finish_non_exhaustive()
    }
}

impl Decoder {
    /// Opens the file at this path. It holds its caller for [`SLOWEST`] at the most, so it is called off the thread that
    /// draws, as is [`open`](Self::open).
    pub fn at(path: &Path) -> Result<Self, Fault> {
        let path = path.to_owned();
        within(SLOWEST, move || {
            let unreadable = |error: std::io::Error| Fault::Unreadable(error.kind());
            // Looked at first, since to open a pipe is to wait for its other end.
            if !std::fs::metadata(&path).map_err(unreadable)?.is_file() {
                return Err(Fault::Unreadable(ErrorKind::InvalidInput));
            }
            Self::of(File::open(&path).map_err(unreadable)?)
        })
    }

    /// Reads what an open file says of its sound, from the file's beginning, wherever its descriptor stands. Each read names
    /// its place, so whoever else moves the descriptor meanwhile changes nothing here. On Windows such a read moves it too:
    /// whoever reads the same file by where it stands opens one of their own, since a cloned one stands where this does.
    pub fn open(file: File) -> Result<Self, Fault> {
        within(SLOWEST, move || Self::of(file))
    }

    fn of(file: File) -> Result<Self, Fault> {
        let about = file
            .metadata()
            .map_err(|error| Fault::Unreadable(error.kind()))?;
        if !about.is_file() {
            return Err(Fault::Unreadable(ErrorKind::InvalidInput));
        }
        if about.len() > LONGEST {
            return Err(Fault::TooLong);
        }
        guard(|| Self::read_head(file, about.len()))
    }

    fn read_head(file: File, length: u64) -> Result<Self, Fault> {
        let (mut bounded, left, is_mp4) = Bounded::new(file, length);
        left.set(READ_AT_ONCE);
        bounded
            .skip_tags()
            .map_err(|error| fault(&Error::IoError(error)))?;
        let is_aac = is_adts(&mut bounded).map_err(|error| fault(&Error::IoError(error)))?;
        let stream = MediaSourceStream::new(Box::new(bounded), Default::default());
        let probe = symphonia::default::get_probe();
        let reader = probe
            .probe(&Hint::new(), stream, Default::default(), Default::default())
            .map_err(|error| match fault(&error) {
                Fault::Codec(_) | Fault::Damaged if is_aac => Fault::Codec(Some("AAC")),
                Fault::Codec(_) => Fault::UnknownKind,
                fault => fault,
            })?;
        is_mp4.set(reader.format_info().format == FORMAT_ID_ISOMP4);
        let has_picture = reader
            .tracks()
            .iter()
            .any(|track| track.track_type() == Some(TrackType::Video));
        let (track, codec) = choose(&*reader)?;
        // Without a time base a packet says no place. Each format above has one.
        let base = track
            .time_base
            .or_else(|| TimeBase::try_from_recip(codec.shape().rate()))
            .ok_or(Fault::Damaged)?;
        // Opus gives some frames before the sound begins. Matroska counts its packets from after those, and the others
        // from before.
        let early = match reader.format_info().format {
            FORMAT_ID_MKV => 0,
            _ => codec.early(),
        };
        let opened = Opened {
            track: track.id,
            base,
            early,
            codec,
            left,
            length,
            wanted: 0,
            next: None,
            is_past: false,
            failed: 0,
            reader,
        };
        let told = opened.told(&track);
        opened.left.set(0);
        Ok(Self {
            shape: opened.codec.shape(),
            length: told,
            codec_name: opened.codec.name(),
            has_picture,
            file: Some(opened),
            number: 0,
        })
    }

    /// The name of its sound's codec, such as `Vorbis`.
    pub fn codec(&self) -> &'static str {
        self.codec_name
    }

    /// Whether the file has moving pictures too, which this doesn't show.
    pub fn has_picture(&self) -> bool {
        self.has_picture
    }

    /// Does one piece of work with the file. A fault of the file's is the last.
    fn work<T>(&mut self, work: impl FnOnce(&mut Opened) -> Result<T, Fault>) -> Result<T, Fault> {
        let mut file = self.file.take().ok_or(Fault::Damaged)?;
        let (done, file) = guard(move || work(&mut file).map(|done| (done, file)))?;
        self.file = Some(file);
        Ok(done)
    }
}

/// `symphonia` panics on some damaged files, by a sum that overflows. That is a damaged file, and nothing more.
fn guard<T>(work: impl FnOnce() -> Result<T, Fault>) -> Result<T, Fault> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Fault::Damaged))
}

fn fault(error: &Error) -> Fault {
    match error {
        Error::IoError(error) => match error.kind() {
            ErrorKind::UnexpectedEof | ErrorKind::QuotaExceeded | ErrorKind::Other => {
                Fault::Damaged
            }
            kind => Fault::Unreadable(kind),
        },
        Error::Unsupported(_) => Fault::Codec(None),
        // A malformed file, a place that isn't there, or more than a limit; and what a later version may add.
        _ => Fault::Damaged,
    }
}

/// Whether a file begins as bare AAC does, which no reader here knows: a word of twelve ones, and a layer of zero.
fn is_adts(file: &mut Bounded) -> std::io::Result<bool> {
    let mut head = [0; 2];
    let count = file.read(&mut head)?;
    file.rewind()?;
    Ok(count == 2 && head[0] == 0xFF && head[1] & 0xF6 == 0xF0)
}

/// The first sound that can be played, or why the first can't.
fn choose(reader: &dyn FormatReader) -> Result<(Track, Codec), Fault> {
    let mut why = Fault::NoSound;
    for track in reader.tracks() {
        let params = track.codec_params.as_ref();
        let Some(params) = params.and_then(|params| params.audio()) else {
            continue;
        };
        match Codec::new(params) {
            Ok(codec) => return Ok((track.clone(), codec)),
            Err(fault) if why == Fault::NoSound => why = fault,
            Err(_) => {}
        }
    }
    Err(why)
}

/// An open file, and how far its decoding is.
struct Opened {
    reader: Box<dyn FormatReader>,
    track: u32,
    base: TimeBase,
    /// How many frames the first packet's place lies before the sound's beginning.
    early: u64,
    codec: Codec,
    left: Allowance,
    length: u64,
    /// The first frame that is asked for: what is decoded before it is dropped.
    wanted: u64,
    /// The place after the last frame that was decoded since the last seek.
    next: Option<u64>,
    /// Whether the last seek went past the end. Where a reader is then isn't said, so it isn't read.
    is_past: bool,
    /// How many times it failed since a packet was decoded.
    failed: usize,
}

impl Opened {
    /// The length that the file tells of this track.
    fn told(&self, track: &Track) -> Option<Duration> {
        let rate = self.codec.shape();
        let frames = track
            .num_frames
            .map(|frames| rate.time(frames.saturating_sub(self.early)));
        let media = self.reader.media_info();
        let whole = || {
            let time = media.time_base?.calc_duration(media.duration?)?;
            u64::try_from(time.as_nanos())
                .ok()
                .map(Duration::from_nanos)
        };
        frames
            .or_else(whole)
            .filter(|told| !told.is_zero() && *told <= LONGEST_TOLD)
    }

    fn seek(&mut self, to: Duration) -> Result<(), Fault> {
        let shape = self.codec.shape();
        self.wanted = shape.frames(to);
        self.next = None;
        self.is_past = false;
        self.failed = 0;
        self.codec.reset();
        // An MP3 or a FLAC without an index is read through to the place, and a damaged one perhaps twice.
        self.left
            .set(self.length.saturating_mul(2).saturating_add(READ_AT_ONCE));
        let from = to
            .saturating_sub(EARLY)
            .saturating_add(shape.time(self.early));
        let time = Time::try_from_nanos_u128(from.as_nanos()).ok_or(Fault::Damaged)?;
        let to = SeekTo::Time {
            time,
            track_id: Some(self.track),
        };
        match self.reader.seek(SeekMode::Accurate, to) {
            Ok(_) => Ok(()),
            Err(Error::SeekError(SeekErrorKind::OutOfRange)) => {
                self.is_past = true;
                Ok(())
            }
            Err(error) => Err(fault(&error)),
        }
    }

    fn read(&mut self, number: u32) -> Result<Read, Fault> {
        if self.is_past {
            return Ok(self.end(number));
        }
        for _ in 0..PACKETS_AT_ONCE {
            self.left.set(READ_AT_ONCE);
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) | Err(Error::ResetRequired) => return Ok(self.end(number)),
                // One that was cut short plays as far as it goes.
                Err(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(self.end(number));
                }
                // What can't be read in the middle is left out. Where nothing can be any more, that is counted too.
                Err(Error::DecodeError(_)) => {
                    self.fail()?;
                    continue;
                }
                Err(error) => return Err(fault(&error)),
            };
            if packet.track_id != self.track {
                continue;
            }
            if let Some(piece) = self.decode(&packet, number)? {
                return Ok(Read::Piece(piece));
            }
        }
        Ok(Read::Later)
    }

    fn fail(&mut self) -> Result<(), Fault> {
        self.failed += 1;
        if self.failed < MOST_FAILED {
            Ok(())
        } else {
            Err(Fault::Damaged)
        }
    }

    fn end(&self, number: u32) -> Read {
        let at = self.next;
        Read::End { number, at }
    }

    /// The samples of a packet from the wanted frame on, or `None` where there are none.
    fn decode(&mut self, packet: &Packet, number: u32) -> Result<Option<Piece>, Fault> {
        let shape = self.codec.shape();
        let Some(mut samples) = self.codec.decode(packet)? else {
            // It is left out, and what follows it keeps its own place.
            return self.fail().map(|()| None);
        };
        self.failed = 0;
        let channels = shape.channels();
        let count = |samples: &[f32]| u64::try_from(samples.len() / channels).unwrap_or(u64::MAX);
        let told = self.place(packet);
        // Matroska tells a place to a thousandth of a second, so one that is near the last packet's end is that end.
        let near = i64::from(shape.rate() / 50);
        let mut at = match self.next.and_then(|next| i64::try_from(next).ok()) {
            Some(next) if told.abs_diff(next) <= near.unsigned_abs() => next,
            _ => told,
        };
        let frames = i64::try_from(count(&samples)).map_err(|_| Fault::Damaged)?;
        let end = at.checked_add(frames).ok_or(Fault::Damaged)?;
        let wanted = i64::try_from(self.wanted).map_err(|_| Fault::Damaged)?;
        if let Ok(end) = u64::try_from(end) {
            self.next = Some(end);
        }
        let before = wanted.saturating_sub(at).clamp(0, frames);
        at += before;
        let before = usize::try_from(before).unwrap_or(usize::MAX);
        samples.drain(..before.saturating_mul(channels).min(samples.len()));
        Ok(match u64::try_from(at) {
            Ok(at) if !samples.is_empty() => Some(Piece {
                number,
                at,
                samples,
            }),
            _ => None,
        })
    }

    /// The place of the first frame that a packet gives.
    fn place(&self, packet: &Packet) -> i64 {
        let rate = i128::from(self.codec.shape().rate());
        let base = self.base;
        let ticks = i128::from(packet.pts.get()) + i128::from(packet.trim_start.get());
        let frames = ticks * i128::from(base.numer.get()) * rate / i128::from(base.denom.get());
        let place = frames - i128::from(self.early);
        i64::try_from(place).unwrap_or(if place < 0 { i64::MIN } else { i64::MAX })
    }
}

impl Source for Decoder {
    fn shape(&self) -> Shape {
        self.shape
    }

    fn length(&self) -> Option<Duration> {
        self.length
    }

    fn seek(&mut self, number: u32, to: Duration) -> Result<(), Fault> {
        self.number = number;
        self.work(|file| file.seek(to))
    }

    fn read(&mut self) -> Result<Read, Fault> {
        let number = self.number;
        self.work(|file| file.read(number))
    }
}
