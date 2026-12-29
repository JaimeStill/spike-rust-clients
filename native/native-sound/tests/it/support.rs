//! What the tests share: a sound whose every moment is known, and files that hold it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use native_sound::{Decoder, Fault, Piece, Read, Shape, Source};

/// Far longer than anything here takes.
pub const PATIENCE: Duration = Duration::from_secs(20);

/// The left channel of each `sweep` file at a frame: a tone that climbs from 200 Hz by 1,400 Hz a second, so that no two
/// places sound the same. The right one is half as loud.
#[expect(clippy::cast_precision_loss, reason = "a place in a short file")]
pub fn sweep(frame: i64, rate: u32) -> f64 {
    let time = frame as f64 / f64::from(rate);
    0.4 * (std::f64::consts::TAU * (200.0 * time + 700.0 * time * time)).sin()
}

/// One of the files beside the tests.
pub fn file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/files")
        .join(name)
}

/// A file that is gone once this is dropped.
pub struct Written(PathBuf);

impl Deref for Written {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Written {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// A file of these bytes.
pub fn written(name: &str, bytes: &[u8]) -> Written {
    let path =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}-{name}", std::process::id()));
    fs::write(&path, bytes).unwrap();
    Written(path)
}

/// A WAV file's 44 bytes of head, true or not, for samples of 16 bits.
pub fn wav_head(rate: u32, channels: u16, data: u32) -> Vec<u8> {
    let frame = channels.saturating_mul(2);
    let mut head = Vec::new();
    head.extend(b"RIFF");
    head.extend(data.saturating_add(36).to_le_bytes());
    head.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    head.extend(channels.to_le_bytes());
    head.extend(rate.to_le_bytes());
    head.extend(rate.saturating_mul(u32::from(frame)).to_le_bytes());
    head.extend(frame.to_le_bytes());
    head.extend(16_u16.to_le_bytes());
    head.extend(b"data");
    head.extend(data.to_le_bytes());
    head
}

/// The sweep as a WAV file in stereo, and its samples as they are to be heard.
pub fn wav(rate: u32, frames: i64) -> (Vec<u8>, Vec<f32>) {
    let mut bytes = wav_head(rate, 2, u32::try_from(frames).unwrap() * 4);
    let mut samples = Vec::new();
    for frame in 0..frames {
        for part in [1.0, 0.5] {
            #[expect(clippy::cast_possible_truncation, reason = "it is less than one")]
            let sample = (sweep(frame, rate) * part * 32_768.0) as i16;
            bytes.extend(sample.to_le_bytes());
            samples.push(f32::from(sample) / 32_768.0);
        }
    }
    (bytes, samples)
}

/// Every piece from where the decoder is to its end, and where that is.
pub fn rest(decoder: &mut Decoder) -> Result<(Vec<Piece>, Option<u64>), Fault> {
    let mut pieces = Vec::new();
    loop {
        match decoder.read()? {
            Read::Piece(piece) => pieces.push(piece),
            Read::End { at, .. } => return Ok((pieces, at)),
            Read::Later => {}
        }
    }
}

/// So many frames of stereo from the wanted place on, and the place they are told to be from.
pub fn after(decoder: &mut Decoder, number: u32, to: Duration, frames: usize) -> (u64, Vec<f32>) {
    decoder.seek(number, to).unwrap();
    let mut first = None;
    let mut samples = Vec::new();
    while samples.len() < frames * 2 {
        match decoder.read().unwrap() {
            Read::Piece(piece) => {
                assert_eq!(piece.number, number);
                first.get_or_insert(piece.at);
                samples.extend(piece.samples);
            }
            Read::End { .. } => break,
            Read::Later => {}
        }
    }
    (first.unwrap(), samples)
}

/// How many frames these samples of the sweep lie behind the place they are told to be from, and how far they are from it
/// there: 0 where they are alike, 1 where they have nothing in common.
pub fn off(samples: &[f32], at: u64, rate: u32) -> (i64, f64) {
    let at = i64::try_from(at).unwrap();
    let left: Vec<f64> = samples.iter().step_by(2).map(|&x| f64::from(x)).collect();
    let power: f64 = left.iter().map(|x| x * x).sum();
    let error = |lag: i64| {
        let sum: f64 = (0_i64..)
            .zip(&left)
            .map(|(frame, x)| (sweep(at + frame - lag, rate) - x).powi(2))
            .sum();
        (sum / power).sqrt()
    };
    (-300..=300)
        .map(|lag| (lag, error(lag)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

/// Waits for what another thread brings about.
pub fn eventually(what: &str, mut holds: impl FnMut() -> bool) {
    let begin = Instant::now();
    while !holds() {
        assert!(begin.elapsed() < PATIENCE, "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A source, of one channel and 1,000 frames a second at first, that is told what to answer, and says when it was dropped.
pub struct Told {
    pub asks: Arc<AtomicU32>,
    pub is_gone: Arc<AtomicBool>,
    pub length: Option<Duration>,
    pub shape: Shape,
    answer: Box<dyn FnMut(u32) -> Result<Read, Fault> + Send>,
    number: u32,
}

impl Told {
    pub fn new(answer: impl FnMut(u32) -> Result<Read, Fault> + Send + 'static) -> Self {
        Self {
            asks: Arc::default(),
            is_gone: Arc::default(),
            length: Some(Duration::from_secs(10)),
            shape: Shape::new(1_000, 1).unwrap(),
            answer: Box::new(answer),
            number: 0,
        }
    }
}

impl Source for Told {
    fn shape(&self) -> Shape {
        self.shape
    }
    fn length(&self) -> Option<Duration> {
        self.length
    }
    fn seek(&mut self, number: u32, _: Duration) -> Result<(), Fault> {
        self.number = number;
        Ok(())
    }
    fn read(&mut self) -> Result<Read, Fault> {
        self.asks.fetch_add(1, Ordering::Relaxed);
        (self.answer)(self.number)
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        self.is_gone.store(true, Ordering::Release);
    }
}
