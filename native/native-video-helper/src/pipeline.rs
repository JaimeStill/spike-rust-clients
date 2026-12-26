//! The pipeline of GStreamer that decodes the file, and what it is made to say.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use gstreamer as gst;
use gstreamer_app as gst_app;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use native_video::wire::{LONGEST_PIECE, Lack, RATE, Said, Track, Why};
use native_video::{Colours, Frame, Kind, Matrix, Turn};

use crate::plugins;
use crate::talk::{Side, Talk, leave};

/// Of the messages that this program sends itself.
const READY: &str = "ready";
const SEEK: &str = "seek";

/// What the threads that GStreamer decodes on have between them.
struct Shared {
    talk: Arc<Talk>,
    /// Which seeks were begun, by GStreamer's number for each and by ours. The last two are enough: one begins once the one
    /// before it has flushed.
    seeks: Mutex<Vec<(gst::Seqnum, u32)>>,
    /// Which kinds are decoded.
    kinds: Mutex<Vec<Side>>,
}

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn begin(talk: &Talk) {
    if gst::init().is_err() {
        talk.fail(Why::NoPlugins);
    }
    if let Err(why) = plugins::load() {
        talk.fail(why);
    }
}

/// Says for which kinds there is what `decodebin` would take, by the same two marks: what it is for, and a rank that isn't
/// nothing. None is made, so one that is there and doesn't work is told as there.
pub fn kinds(talk: &Talk) -> ! {
    begin(talk);
    let of = gst::ElementFactoryType::DECODER | gst::ElementFactoryType::DEMUXER;
    let found = gst::ElementFactory::factories_with_type(of, gst::Rank::MARGINAL);
    let cuts = gst::ElementFactory::factories_with_type(
        gst::ElementFactoryType::PARSER,
        gst::Rank::MARGINAL,
    );
    let is_there = |kind: &Kind| {
        // What cuts a stream takes the caps of its decoder too, and decodes nothing.
        let found = if *kind == Kind::AacStream {
            &cuts
        } else {
            &found
        };
        let caps = kind.named().caps.parse::<gst::Caps>();
        caps.is_ok_and(|caps| found.iter().any(|it| it.can_sink_any_caps(&caps)))
    };
    let has = Kind::ALL.into_iter().filter(is_there).collect();
    talk.say(&Said::Kinds(has));
    leave()
}

/// Decodes this program's input, as it is asked, until its socket closes or this can't go on, and says why. The pipeline is
/// left as it is, and never taken down: where a file ends in an error, GStreamer's own threads may be at work on it, and
/// then two of them wait for each other without an end.
pub fn play(talk: &Arc<Talk>) -> ! {
    begin(talk);
    let pipeline = gst::Pipeline::new();
    // What fails to be made isn't there.
    talk.fail(run(talk, &pipeline).unwrap_or(Why::NoPlugins))
}

fn run(talk: &Arc<Talk>, pipeline: &gst::Pipeline) -> Result<Why, gst::glib::BoolError> {
    let shared = Arc::new(Shared {
        talk: Arc::clone(talk),
        seeks: Mutex::default(),
        kinds: Mutex::default(),
    });
    // Not `fdsrc`, by which some files ended early (decision 0012).
    let source = gst::ElementFactory::make("filesrc");
    let source = source.property("location", "/proc/self/fd/0").build()?;
    // Not `decodebin3`, which hangs where a decoder is missing.
    let decodes = gst::ElementFactory::make("decodebin").build()?;
    pipeline.add_many([&source, &decodes])?;
    source.link(&decodes)?;
    let bus = pipeline
        .bus()
        .ok_or_else(|| gst::glib::bool_error!("no bus"))?;
    let (to, at) = (pipeline.downgrade(), Arc::clone(&shared));
    decodes.connect_pad_added(move |_, pad| {
        if let Some(pipeline) = to.upgrade() {
            // One that can't be joined on isn't decoded, and is said to be missing.
            _ = join(&pipeline, pad, &at);
        }
    });
    let tells = |bus: &gst::Bus, name| {
        let message = gst::message::Application::new(gst::Structure::new_empty(name));
        // It fails as the pipeline ends, and then nobody needs it.
        _ = bus.post(message);
    };
    let own = bus.clone();
    // After what is said to be missing, on the same way.
    decodes.connect_no_more_pads(move |_| tells(&own, READY));
    let (own, listens) = (bus.clone(), Arc::clone(talk));
    thread::spawn(move || listens.listen(|| tells(&own, SEEK)));
    if pipeline.set_state(gst::State::Playing).is_err() {
        return Ok(Why::Damaged);
    }

    let mut lacks = Vec::new();
    let mut is_ready = false;
    for message in bus.iter_timed(gst::ClockTime::NONE) {
        let name = message.structure().map(|it| it.name().as_str());
        match message.view() {
            gst::MessageView::Element(_) if name == Some("missing-plugin") => {
                // A codec for words in the picture may be missing too, and stops nothing.
                let lack = message.structure().map(lack);
                lacks.extend(
                    lack.filter(|it| {
                        it.kind.starts_with("video/") || it.kind.starts_with("audio/")
                    }),
                );
            }
            gst::MessageView::Application(_) if name == Some(READY) => {
                is_ready = true;
                shared.ready(&lacks, pipeline.query_duration::<gst::ClockTime>());
            }
            gst::MessageView::Application(_) if name == Some(SEEK) => {
                if !shared.seek(pipeline) {
                    return Ok(Why::Damaged);
                }
            }
            gst::MessageView::Error(error) => {
                return Ok(why(&error.error(), lacks, is_ready));
            }
            _ => {}
        }
    }
    Ok(Why::Damaged)
}

/// What a message says is missing. A kind that is also asked for before there is a file has one name, by whichever way a
/// person hears of it: GStreamer's own would name the profile too, such as "H.264 (High Profile) decoder".
fn lack(said: &gst::StructureRef) -> Lack {
    let caps = said.get::<gst::Caps>("detail").ok();
    let is_it = |kind: &Kind, is_close: fn(&gst::Caps, &gst::Caps) -> bool| {
        let own = kind.named().caps.parse::<gst::Caps>();
        own.is_ok_and(|own| caps.as_ref().is_some_and(|it| is_close(it, &own)))
    };
    // All of a stream that nobody has cut yet is AAC too, so the one that says more goes before.
    let mut last_first = Kind::ALL.iter().rev();
    let known = last_first
        .find(|it| is_it(it, |said, own| said.is_subset(own)))
        .or_else(|| {
            let mut all = Kind::ALL.iter();
            all.find(|it| is_it(it, |said, own| said.can_intersect(own)))
        });
    let name = known.map(|it| it.named().words.to_owned());
    let kind = caps
        .as_ref()
        .and_then(|it| Some(it.structure(0)?.name().to_string()));
    Lack {
        kind: kind.unwrap_or_default(),
        name: name.or_else(|| said.get("name").ok()).unwrap_or_default(),
    }
}

/// What GStreamer calls the files that none of the plugins here reads.
const UNREAD: &str = "video/x-msvideo";

/// Why nothing goes on, before anything plays and after.
fn why(error: &gst::glib::Error, lacks: Vec<Lack>, is_ready: bool) -> Why {
    // The picture's goes before the sound's, as before there was a file, in whatever order they were found missing.
    let (sounds, others): (Vec<_>, Vec<_>) = lacks
        .into_iter()
        .partition(|it| it.kind.starts_with("audio/"));
    let mut lacks = others.into_iter().take(1).chain(sounds);
    // Nothing plays since that is missing, whatever else came of it: a reader that nobody takes from fails too.
    if let Some(lack) = lacks.next().filter(|_| !is_ready) {
        return if lack.kind == UNREAD {
            Why::NotPlayed
        } else {
            Why::NoDecoder(lack, lacks.next())
        };
    }
    match error.kind::<gst::StreamError>() {
        Some(
            gst::StreamError::CodecNotFound
            | gst::StreamError::TypeNotFound
            | gst::StreamError::WrongType,
        ) => Why::UnknownKind,
        _ => Why::Damaged,
    }
}

impl Shared {
    fn ready(&self, lacks: &[Lack], length: Option<gst::ClockTime>) {
        let kinds = open(&self.kinds).clone();
        let track = |kind, begins: &str| {
            let lack = lacks.iter().find(|it| it.kind.starts_with(begins));
            match lack {
                _ if kinds.contains(&kind) => Track::Plays,
                Some(lack) => Track::Lacks(lack.clone()),
                None => Track::None,
            }
        };
        self.talk.ready(&Said::Ready {
            length: length.map(Into::into),
            picture: track(Side::Picture, "video/"),
            sound: track(Side::Sound, "audio/"),
        });
    }

    /// Does the last seek that was asked for, if it isn't done yet. `false` where the file can't be sought in.
    fn seek(&self, pipeline: &gst::Pipeline) -> bool {
        let Some((number, to)) = self.talk.wish() else {
            return true;
        };
        let seqnum = gst::Seqnum::next();
        let mut seeks = open(&self.seeks);
        if seeks.len() > 1 {
            seeks.remove(0);
        }
        seeks.push((seqnum, number));
        drop(seeks);
        let to = gst::ClockTime::try_from(to).unwrap_or(gst::ClockTime::MAX);
        let flags = gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE;
        let (set, none) = (gst::SeekType::Set, gst::SeekType::None);
        let event = gst::event::Seek::builder(1.0, flags, set, to, none, gst::ClockTime::NONE);
        pipeline.send_event(event.seqnum(seqnum).build())
    }
}

/// One of the two ends that decoded samples come to, on a thread of its own.
struct End {
    kind: Side,
    shared: Arc<Shared>,
    /// The number of the seek that what comes now answers.
    number: AtomicU32,
    turn: Mutex<Turn>,
    /// Where the next sound is, if it doesn't say.
    next: Mutex<Duration>,
}

/// Joins what decodes this pad's kind to an end for it, the first of its kind. All else that a file has goes nowhere.
fn join(
    pipeline: &gst::Pipeline,
    pad: &gst::Pad,
    shared: &Arc<Shared>,
) -> Result<(), gst::glib::BoolError> {
    let caps = pad.current_caps().unwrap_or_else(|| pad.query_caps(None));
    let name = caps.structure(0).map_or("", |it| it.name().as_str());
    let kind = match name {
        "video/x-raw" => Some(Side::Picture),
        "audio/x-raw" => Some(Side::Sound),
        _ => None,
    };
    let kind = kind.filter(|it| !open(&shared.kinds).contains(it));
    let make = gst::ElementFactory::make;
    let mut row = Vec::new();
    match kind {
        None => row.push(
            make("fakesink")
                .property("sync", false)
                .property("async", false)
                .build()?,
        ),
        Some(kind) => {
            let through: &[&str] = match kind {
                Side::Picture => &["videoconvert"],
                Side::Sound => &["audioconvert", "audioresample"],
            };
            for name in through {
                row.push(make(name).build()?);
            }
            row.push(end(kind, shared)?.upcast());
        }
    }
    pipeline.add_many(&row)?;
    gst::Element::link_many(&row)?;
    for element in row.iter().rev() {
        element.sync_state_with_parent()?;
    }
    let into = row.first().and_then(|it| it.static_pad("sink"));
    let into = into.ok_or_else(|| gst::glib::bool_error!("no way in"))?;
    pad.link(&into)
        .map_err(|_| gst::glib::bool_error!("it doesn't join"))?;
    open(&shared.kinds).extend(kind);
    Ok(())
}

fn end(kind: Side, shared: &Arc<Shared>) -> Result<gst_app::AppSink, gst::glib::BoolError> {
    let caps = match kind {
        Side::Picture => gst::Caps::builder("video/x-raw")
            .field("format", "I420")
            .build(),
        Side::Sound => gst::Caps::builder("audio/x-raw")
            .field("format", "F32LE")
            .field("layout", "interleaved")
            .field("channels", 2)
            .field("rate", RATE.cast_signed())
            .build(),
    };
    let end = Arc::new(End {
        kind,
        shared: Arc::clone(shared),
        number: AtomicU32::new(0),
        turn: Mutex::default(),
        next: Mutex::default(),
    });
    let (takes, ends, sees) = (Arc::clone(&end), Arc::clone(&end), end);
    let callbacks = gst_app::AppSinkCallbacks::builder()
        .new_sample(move |sink| {
            let sample = sink.pull_sample().map_err(|_| gst::FlowError::Eos)?;
            takes.take(&sample)
        })
        .eos(move |_| ends.end())
        .build();
    let sink = gst_app::AppSink::builder()
        .caps(&caps)
        .sync(false)
        .async_(false)
        .enable_last_sample(false)
        .max_buffers(1)
        .callbacks(callbacks)
        .build();
    let pad = sink
        .static_pad("sink")
        .ok_or_else(|| gst::glib::bool_error!("no way in"))?;
    pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
        if let Some(event) = info.event() {
            sees.see(event);
        }
        gst::PadProbeReturn::Ok
    });
    Ok(sink)
}

impl End {
    fn number(&self) -> u32 {
        self.number.load(Ordering::Acquire)
    }

    /// What is told on the way that the samples come by, before them.
    fn see(&self, event: &gst::EventRef) {
        match event.view() {
            gst::EventView::Segment(_) => {
                let seeks = open(&self.shared.seeks);
                // Before the first seek it is one of GStreamer's own.
                let known = seeks.iter().find(|(seqnum, _)| *seqnum == event.seqnum());
                if let Some(&(_, number)) = known {
                    self.number.store(number, Ordering::Release);
                }
            }
            gst::EventView::Tag(tag) => {
                if let Some(told) = tag.tag().index::<gst::tags::ImageOrientation>(0) {
                    *open(&self.turn) = turn(told.get());
                }
            }
            _ => {}
        }
    }

    fn end(&self) {
        let number = self.number();
        self.shared.talk.say(&match self.kind {
            Side::Picture => Said::PicturesEnd(number),
            Side::Sound => Said::SoundEnd(number),
        });
    }

    fn take(&self, sample: &gst::Sample) -> Result<gst::FlowSuccess, gst::FlowError> {
        let buffer = sample.buffer().ok_or(gst::FlowError::Error)?;
        let time = buffer.pts().and_then(|pts| {
            let segment = sample.segment()?.downcast_ref::<gst::ClockTime>()?;
            segment.to_stream_time(pts).map(Duration::from)
        });
        let at = time.unwrap_or_else(|| *open(&self.next));
        match self.kind {
            Side::Picture => self.picture(sample, buffer, at),
            Side::Sound => self.sound(buffer, at),
        }
    }

    fn picture(
        &self,
        sample: &gst::Sample,
        buffer: &gst::BufferRef,
        at: Duration,
    ) -> Result<gst::FlowSuccess, gst::FlowError> {
        let number = self.number();
        // Waited for before its pixels are copied, so that no more lie here than there is room for.
        if !self.shared.talk.may(Side::Picture, number) {
            return Ok(gst::FlowSuccess::Ok);
        }
        let caps = sample.caps().ok_or(gst::FlowError::Error)?;
        let info =
            gst_video::VideoInfo::from_caps(caps).map_err(|_| gst::FlowError::NotNegotiated)?;
        let size = (info.width(), info.height());
        if Frame::bytes(size).is_none() {
            self.shared.talk.fail(Why::TooLarge);
        }
        let pixels = pixels(buffer, &info).ok_or(gst::FlowError::Error)?;
        let lasts = buffer.duration().map(Duration::from);
        let lasts = lasts.unwrap_or_else(|| {
            let (frames, seconds) = (info.fps().numer(), info.fps().denom());
            let (frames, seconds) = (frames.unsigned_abs(), seconds.unsigned_abs());
            Duration::from_secs(seconds.into())
                .checked_div(frames)
                .unwrap_or_default()
        });
        *open(&self.next) = at.saturating_add(lasts);
        let frame = Frame {
            at,
            lasts,
            size,
            pixel: shape(info.par()),
            turn: *open(&self.turn),
            colours: colours(&info),
            pixels: Arc::new(pixels),
        };
        self.shared.talk.say(&Said::Picture(number, frame));
        Ok(gst::FlowSuccess::Ok)
    }

    fn sound(
        &self,
        buffer: &gst::BufferRef,
        at: Duration,
    ) -> Result<gst::FlowSuccess, gst::FlowError> {
        let number = self.number();
        let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
        let (samples, _) = map.as_chunks::<4>();
        let mut at = at;
        // Whole frames alone: each is two samples.
        for piece in samples.chunks(LONGEST_PIECE * 2) {
            let piece = &piece[..piece.len() / 2 * 2];
            if piece.is_empty() {
                break;
            }
            if !self.shared.talk.may(Side::Sound, number) {
                return Ok(gst::FlowSuccess::Ok);
            }
            let samples = piece.iter().copied().map(f32::from_le_bytes).collect();
            self.shared.talk.say(&Said::Sound(number, at, samples));
            let frames = piece.len() as u64 / 2;
            at += Duration::from_nanos(frames * 1_000_000_000 / u64::from(RATE));
        }
        *open(&self.next) = at;
        Ok(gst::FlowSuccess::Ok)
    }
}

/// The three planes without what lies between their rows.
fn pixels(buffer: &gst::BufferRef, info: &gst_video::VideoInfo) -> Option<Vec<u8>> {
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, info).ok()?;
    let size = (info.width(), info.height());
    let small = native_video::half(size);
    let mut pixels = Vec::with_capacity(Frame::bytes(size)?);
    for (plane, (wide, high)) in (0..).zip([size, small, small]) {
        let stride = usize::try_from(*frame.plane_stride().get(plane as usize)?).ok()?;
        let rows = frame.plane_data(plane).ok()?.chunks(stride.max(1));
        for row in rows.take(high as usize) {
            pixels.extend(row.get(..wide as usize)?);
        }
    }
    (pixels.len() == Frame::bytes(size)?).then_some(pixels)
}

/// The shape of a pixel, as a frame can tell it. One that makes no sense is square.
fn shape(par: gst::Fraction) -> (u32, u32) {
    let side = |it: i32| {
        u32::try_from(it)
            .ok()
            .filter(|it| (1..=0xFFFF).contains(it))
    };
    side(par.numer()).zip(side(par.denom())).unwrap_or((1, 1))
}

fn colours(info: &gst_video::VideoInfo) -> Colours {
    let told = info.colorimetry();
    let unnamed = Colours::unnamed(info.height());
    Colours {
        matrix: match told.matrix() {
            gst_video::VideoColorMatrix::Bt601 | gst_video::VideoColorMatrix::Fcc => Matrix::Bt601,
            gst_video::VideoColorMatrix::Bt709 | gst_video::VideoColorMatrix::Smpte240m => {
                Matrix::Bt709
            }
            gst_video::VideoColorMatrix::Bt2020 => Matrix::Bt2020,
            _ => unnamed.matrix,
        },
        is_full: told.range() == gst_video::VideoColorRange::Range0_255,
        is_hdr: matches!(
            told.transfer(),
            gst_video::VideoTransferFunction::Smpte2084
                | gst_video::VideoTransferFunction::AribStdB67
        ),
    }
}

/// GStreamer's words for it: `rotate-90`, or `flip-rotate-90`, which is flipped first.
fn turn(told: &str) -> Turn {
    let turned = told.strip_prefix("flip-");
    Turn {
        quarters: match turned.unwrap_or(told) {
            "rotate-90" => 1,
            "rotate-180" => 2,
            "rotate-270" => 3,
            _ => 0,
        },
        is_mirrored: turned.is_some(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails where one does")]
mod tests {
    use super::*;

    /// As GStreamer says it of a file, with more in it than what the kind is known by.
    #[test]
    fn what_a_file_misses_has_the_name_that_it_has_when_it_is_asked_for() {
        gst::init().unwrap();
        let said = |caps: &str| {
            let caps = caps.parse::<gst::Caps>().unwrap();
            let message = gst::Structure::builder("missing-plugin");
            let message = message
                .field("detail", caps)
                .field("name", "GStreamer's own words");
            lack(&message.build())
        };
        for kind in Kind::ALL {
            let named = kind.named();
            let lack = said(&format!("{}, width=(int)64, rate=(int)48000", named.caps));
            assert_eq!(lack.name, named.words);
            assert_eq!(lack.kind, named.caps.split(',').next().unwrap());
        }
        // What cuts the stream is missing until it is cut, and from then on it is the decoder.
        let adts = "audio/mpeg, mpegversion=(int)4, stream-format=(string)adts";
        let cut = |by: &str| said(&format!("{adts}{by}")).name;
        assert_eq!(
            cut(", framed=(boolean)false"),
            Kind::AacStream.named().words
        );
        assert_eq!(cut(", framed=(boolean)true"), Kind::Aac.named().words);
        assert_eq!(cut(""), Kind::Aac.named().words);
        for other in [
            "audio/x-ac3",
            "audio/mpeg, mpegversion=(int)1, layer=(int)3",
        ] {
            assert_eq!(said(other).name, "GStreamer's own words", "{other}");
        }
    }
}
