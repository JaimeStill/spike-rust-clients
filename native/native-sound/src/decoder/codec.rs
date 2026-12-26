//! [`Codec`]: one packet into samples, one or two channels of them, whichever decoder does it.

use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::well_known as id;
use symphonia::core::codecs::audio::{AudioCodecId, AudioCodecParameters, AudioDecoder};
use symphonia::core::errors::Error;
use symphonia::core::packet::Packet;

use super::books;
use super::mix::Mix;
use super::opus::{self, Opus};
use crate::{Fault, Shape};

/// The most channels that are mixed.
const MOST_CHANNELS: usize = 8;

enum By {
    Symphonia(Box<dyn AudioDecoder>),
    Opus { decoder: Box<Opus>, early: u64 },
}

/// The decoder of one track.
pub(super) struct Codec {
    by: By,
    name: &'static str,
    shape: Shape,
    mix: Mix,
}

impl Codec {
    pub fn new(params: &AudioCodecParameters) -> Result<Self, Fault> {
        let name = name(params.codec);
        let is_opus = params.codec == id::CODEC_ID_OPUS;
        let decoders = symphonia::default::get_codecs();
        let (true, Some(name)) = (
            is_opus || decoders.get_audio_decoder(params.codec).is_some(),
            name,
        ) else {
            return Err(Fault::Codec(name));
        };
        // Its difference of two channels has 33 bits, for which the decoder has no room.
        if params.codec == id::CODEC_ID_FLAC && params.bits_per_sample == Some(32) {
            return Err(Fault::Codec(Some("32-bit FLAC")));
        }
        let channels = params.channels.as_ref().ok_or(Fault::Shape)?;
        let rate = if is_opus {
            opus::RATE
        } else {
            params.sample_rate.ok_or(Fault::Shape)?
        };
        let count = channels.count();
        if !(1..=MOST_CHANNELS).contains(&count) {
            return Err(Fault::Shape);
        }
        let mix = Mix::new(channels);
        let shape = Shape::new(rate, if count == 1 { 1 } else { 2 }).ok_or(Fault::Shape)?;
        let head = params.extra_data.as_deref();
        let by = if is_opus {
            By::Opus {
                decoder: Box::new(Opus::new(count, head)?),
                early: u64::from(Opus::skip(head)),
            }
        } else {
            if params.codec == id::CODEC_ID_VORBIS && !books::are_few(head.unwrap_or_default()) {
                return Err(Fault::Damaged);
            }
            // A file may say how much is to be set aside for a packet. What a packet holds is seen when it is there.
            let mut params = params.clone();
            params.max_frames_per_packet = None;
            let decoder = decoders
                .make_audio_decoder(&params, &Default::default())
                .map_err(|_| Fault::Damaged)?;
            By::Symphonia(decoder)
        };
        Ok(Self {
            by,
            name,
            shape,
            mix,
        })
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// How many frames it gives before the sound's beginning, where the format doesn't say so itself.
    pub fn early(&self) -> u64 {
        match self.by {
            By::Opus { early, .. } => early,
            By::Symphonia(_) => 0,
        }
    }

    pub fn reset(&mut self) {
        match &mut self.by {
            By::Opus { decoder, .. } => decoder.reset(),
            By::Symphonia(decoder) => decoder.reset(),
        }
    }

    /// The samples of a packet, or `None` where it can't be decoded. A sound that changes its shape on the way is damaged.
    pub fn decode(&mut self, packet: &Packet) -> Result<Option<Vec<f32>>, Fault> {
        let mut samples = Vec::new();
        match &mut self.by {
            By::Opus { decoder, .. } => {
                if decoder.decode(&packet.data, &mut samples).is_none() {
                    return Ok(None);
                }
                let trim = usize::try_from(packet.trim_end.get()).unwrap_or(usize::MAX);
                let trim = trim.saturating_mul(self.shape.channels());
                samples.truncate(samples.len().saturating_sub(trim));
            }
            By::Symphonia(decoder) => {
                let buffer: GenericAudioBufferRef<'_> = match decoder.decode(packet) {
                    Ok(buffer) => buffer,
                    Err(Error::DecodeError(_) | Error::IoError(_)) => return Ok(None),
                    Err(_) => return Err(Fault::Damaged),
                };
                let is_same = buffer.spec().rate() == self.shape.rate()
                    && buffer.spec().channels().count() == self.mix.channels();
                if !is_same {
                    return Err(Fault::Damaged);
                }
                buffer.copy_to_vec_interleaved(&mut samples);
            }
        }
        self.mix.apply(&mut samples);
        Ok(Some(samples))
    }
}

/// The name that a person knows a codec by.
fn name(codec: AudioCodecId) -> Option<&'static str> {
    Some(match codec {
        id::CODEC_ID_AAC => "AAC",
        id::CODEC_ID_AC3 => "AC-3",
        id::CODEC_ID_AC4 => "AC-4",
        id::CODEC_ID_ALAC => "ALAC",
        id::CODEC_ID_DCA => "DTS",
        id::CODEC_ID_EAC3 => "E-AC-3",
        id::CODEC_ID_FLAC => "FLAC",
        id::CODEC_ID_MONKEYS_AUDIO => "Monkey's Audio",
        id::CODEC_ID_MP1 => "MP1",
        id::CODEC_ID_MP2 => "MP2",
        id::CODEC_ID_MP3 => "MP3",
        id::CODEC_ID_MUSEPACK => "Musepack",
        id::CODEC_ID_OPUS => "Opus",
        id::CODEC_ID_SPEEX => "Speex",
        id::CODEC_ID_TRUEHD => "TrueHD",
        id::CODEC_ID_TTA => "True Audio",
        id::CODEC_ID_VORBIS => "Vorbis",
        id::CODEC_ID_WAVPACK => "WavPack",
        id::CODEC_ID_WMA => "Windows Media Audio",
        // The decoders of plain samples, each by its own word.
        _ => {
            return symphonia::default::get_codecs()
                .get_audio_decoder(codec)
                .map(|_| "PCM");
        }
    })
}
