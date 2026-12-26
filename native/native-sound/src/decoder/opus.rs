//! [`Opus`]: packets of Opus into samples, by `ropus`.

use ropus::opus::decoder::OpusDecoder;

use crate::Fault;

/// Opus is always decoded at this rate.
pub(super) const RATE: u32 = 48_000;
/// The most frames in a packet: 120 ms.
const MOST: usize = 5_760;

/// One stream's decoder.
pub(super) struct Opus {
    decoder: OpusDecoder,
    channels: usize,
    gain: f32,
}

impl Opus {
    /// By the stream's head (RFC 7845, section 5.1), where the file has one. More than two channels are several streams in
    /// one, which isn't played.
    pub fn new(channels: usize, head: Option<&[u8]>) -> Result<Self, Fault> {
        let count = match channels {
            1 => 1,
            2 => 2,
            _ => return Err(Fault::Shape),
        };
        let decoder = OpusDecoder::new(48_000, count).map_err(|_| Fault::Damaged)?;
        let gain = head
            .and_then(|head| head.get(16..18)?.try_into().ok())
            .map_or(0.0, |bytes| f32::from(i16::from_le_bytes(bytes)) / 256.0);
        Ok(Self {
            decoder,
            channels,
            gain: 10_f32.powf(gain / 20.0),
        })
    }

    /// The frames that a decoder gives before the sound begins, by the stream's head.
    pub fn skip(head: Option<&[u8]>) -> u16 {
        head.and_then(|head| head.get(10..12)?.try_into().ok())
            .map_or(0, u16::from_le_bytes)
    }

    /// The samples of one packet, or `None` where it can't be decoded.
    pub fn decode(&mut self, packet: &[u8], samples: &mut Vec<f32>) -> Option<()> {
        samples.resize(MOST * self.channels, 0.0);
        let frames = self
            .decoder
            .decode_float(Some(packet), samples, 5_760, false)
            .ok()?;
        samples.truncate(usize::try_from(frames).ok()? * self.channels);
        for sample in samples {
            *sample *= self.gain;
        }
        Some(())
    }

    pub fn reset(&mut self) {
        self.decoder.reset();
    }
}
