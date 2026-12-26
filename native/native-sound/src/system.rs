//! [`System`] on macOS and Windows: the device that the system plays on, by `cpal`, which no other module names.
//!
//! The device asks for its samples on a thread of the system's that may never wait, so they lie in a [`Ring`] of which no
//! part is locked, and what the player asks is answered from what that thread last wrote down.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, OutputCallbackInfo, StreamConfig};

use crate::ring::Ring;
use crate::{Ear, Fault, Fit, Output, Shape, Speaker};

/// How long the system may take to open a stream.
const PATIENCE: Duration = Duration::from_secs(3);
/// The most channels of a device that are filled. A device that has more is refused.
const MOST_CHANNELS: usize = 64;

/// The system's own sound: here, the device that it plays on.
#[derive(Debug, Clone, Copy)]
pub struct System;

impl System {
    /// The name is for the sound server that Linux has. macOS and Windows show the program's own.
    pub fn new(_name: &str) -> Self {
        Self
    }
}

impl Speaker for System {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(Fault::NoServer)?;
        // The device's own rate: macOS would change it for every other program too.
        let config: StreamConfig = device
            .default_output_config()
            .map_err(|error| fault(&error))?
            .config();
        let channels = usize::from(config.channels);
        if !(1..=MOST_CHANNELS).contains(&channels) {
            return Err(Fault::Refused);
        }
        let fit = Fit::new(shape, config.sample_rate).ok_or(Fault::Refused)?;
        let device_shape = Shape::new(config.sample_rate, u8::from(shape.channels() == 2) + 1)
            .ok_or(Fault::Refused)?;
        let ring = Arc::new(Ring::new(device_shape));
        let taken = Arc::clone(&ring);
        let gone = ear.clone();
        let stream = device
            .build_output_stream(
                config,
                move |to: &mut [f32], about: &OutputCallbackInfo| {
                    let at = about.timestamp();
                    let late = at.playback.saturating_duration_since(at.callback);
                    taken.fill(to, channels, Instant::now(), late);
                },
                move |error| {
                    let is_over = !matches!(
                        error.kind(),
                        ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied | ErrorKind::Xrun
                    );
                    if is_over {
                        gone.gone(Fault::ServerGone);
                    }
                },
                Some(PATIENCE),
            )
            .map_err(|error| fault(&error))?;
        let mut open = Open {
            stream,
            ring,
            ear,
            shape,
            device: device_shape,
            fit,
            fitted: Vec::new(),
            run: 0,
            begins: 0,
            given: 0,
            asked: 0,
            is_finished: false,
        };
        open.wants();
        Ok(Box::new(open))
    }
}

fn fault(error: &cpal::Error) -> Fault {
    match error.kind() {
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => Fault::NoServer,
        _ => Fault::Refused,
    }
}

/// A stream to the device, open until it is dropped.
struct Open {
    stream: cpal::Stream,
    ring: Arc<Ring>,
    ear: Ear,
    /// The sound's shape, and the device's.
    shape: Shape,
    device: Shape,
    fit: Fit,
    fitted: Vec<f32>,
    run: u32,
    /// The frame of the ring that this run began with.
    begins: u64,
    /// How many of the sound's frames were given and asked for since it was opened.
    given: u64,
    asked: u64,
    is_finished: bool,
}

impl Open {
    /// Asks for as much as there is room for, in the sound's own frames.
    fn wants(&mut self) {
        let room = self
            .device
            .time(self.ring.room().saturating_sub(self.waiting()));
        // Two less than would fit, so that no rounding is ever one too many.
        let frames = self.shape.frames(room).saturating_sub(2);
        let more = frames.saturating_sub(self.asked - self.given);
        self.asked += more;
        self.ear.wants(more);
    }

    /// Frames that are fitted and found no room yet.
    fn waiting(&self) -> u64 {
        u64::try_from(self.fitted.len() / self.device.channels()).unwrap_or(0)
    }

    fn put(&mut self) {
        let room = self.ring.room().min(self.waiting());
        let count = usize::try_from(room).unwrap_or(0) * self.device.channels();
        self.ring.put(&self.fitted[..count]);
        self.fitted.drain(..count);
    }

    fn tell(&mut self) {
        let now = Instant::now();
        let heard = self.ring.heard(now);
        let time = self.device.time(heard.saturating_sub(self.begins));
        self.ear.heard(self.run, self.shape.frames(time), now);
        let is_empty = self.waiting() == 0 && heard >= self.ring.put_so_far();
        if self.is_finished && is_empty {
            self.ear.drained(self.run);
        }
    }
}

impl Output for Open {
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
        self.given += u64::try_from(samples.len() / self.shape.channels()).unwrap_or(0);
        self.fit.push(samples, &mut self.fitted);
        self.put();
        Ok(())
    }

    fn run(&mut self, runs: bool) -> Result<(), Fault> {
        self.ring.run(runs);
        let done = if runs {
            self.stream.play()
        } else {
            self.stream.pause()
        };
        done.map_err(|_| Fault::ServerGone)
    }

    fn flush(&mut self, run: u32) -> Result<(), Fault> {
        self.run = run;
        self.is_finished = false;
        self.fitted.clear();
        self.fit.reset();
        self.begins = self.ring.empty();
        self.wants();
        Ok(())
    }

    fn finish(&mut self) -> Result<(), Fault> {
        self.fit.finish(&mut self.fitted);
        self.is_finished = true;
        self.put();
        Ok(())
    }

    fn ask(&mut self) -> Result<(), Fault> {
        self.put();
        self.tell();
        if !self.is_finished {
            self.wants();
        }
        Ok(())
    }
}
