//! [`System`] on Linux: the sound server, PipeWire or PulseAudio, by the protocol both speak over a socket. Nothing is
//! linked for it, and no other module names `pulseaudio`, of which the messages alone are used.
//!
//! Each message is written by the player's thread and each answer read by a thread of the stream's own, which tells the
//! player's ear. So nothing waits for an answer, and no lock is held while one is out.

use std::ffi::CString;
use std::io::{self, BufReader, Cursor, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use pulseaudio::protocol::stream::{BufferAttr, StreamFlags};
use pulseaudio::protocol::{
    self as pa, AuthParams, AuthReply, ChannelMap, Command, CommandReply, CorkStreamParams,
    CreatePlaybackStreamReply, LatencyParams, PlaybackLatency, PlaybackStreamParams, ProtocolError,
    SampleFormat, SampleSpec, SetClientNameReply, TagStructReader,
};

use crate::{Ear, Fault, Output, Shape, Speaker};

/// The longest that the server may take to open a stream, all its answers together, and to take what is written.
const PATIENCE: Duration = Duration::from_secs(3);
/// How much sound lies at the server: long enough for a busy machine, and short enough for a volume to be heard at once.
const AHEAD: Duration = Duration::from_millis(200);
/// The longest message that is read, in bytes. The server's longest here is a stream's few names.
const LONGEST_MESSAGE: u32 = 1 << 20;
/// How many bytes of sound go in one message.
const CHUNK: usize = 1 << 16;
/// How many messages that are no answer may come before one, while a stream is opened.
const MOST_BESIDE: usize = 100;
/// The bytes of a cookie.
const COOKIE: usize = 256;
/// The oldest protocol whose messages are written here.
const OLDEST: u16 = 13;
/// A frame's samples are of four bytes each.
const SAMPLE: usize = size_of::<f32>();

/// The system's own sound: here, the sound server that the person's session has.
#[derive(Debug, Clone)]
pub struct System {
    name: String,
    server: Option<(PathBuf, Option<PathBuf>)>,
}

impl System {
    /// Under this name in the desktop's list of what plays. The server is looked for each time that a sound is first
    /// played.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            server: None,
        }
    }

    /// By this socket, and the cookie in this file, instead of the session's.
    #[must_use]
    pub fn at(mut self, socket: PathBuf, cookie: Option<PathBuf>) -> Self {
        self.server = Some((socket, cookie));
        self
    }
}

impl Speaker for System {
    fn open(&mut self, shape: Shape, ear: Ear) -> Result<Box<dyn Output>, Fault> {
        let (socket, cookie) = match self.server.clone() {
            Some(server) => server,
            None => (
                pulseaudio::socket_path_from_env().ok_or(Fault::NoServer)?,
                pulseaudio::cookie_path_from_env(),
            ),
        };
        let socket = UnixStream::connect(socket).map_err(|_| Fault::NoServer)?;
        Stream::open(socket, &self.cookie(cookie), &self.name, shape, ear)
            .map(|stream| Box::new(stream) as Box<dyn Output>)
    }
}

impl System {
    /// What proves to PulseAudio that this is the person's. PipeWire asks for none, but closes the connection of a client
    /// whose cookie is empty, so where there is none it is sent as zeros.
    fn cookie(&self, path: Option<PathBuf>) -> Vec<u8> {
        let mut cookie = Vec::new();
        let file = path.and_then(|path| std::fs::File::open(path).ok());
        if let Some(file) = file {
            let most = u64::try_from(COOKIE).unwrap_or(0);
            if file.take(most).read_to_end(&mut cookie).is_err() {
                cookie.clear();
            }
        }
        cookie.resize(COOKIE, 0);
        cookie
    }
}

/// What a message is answered for, and the run of sound that it was about: a tag is both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Nothing,
    /// Where the server's count stands as a run begins.
    Start,
    Heard,
    Drained,
}

impl Asked {
    const ALL: [Self; 4] = [Self::Nothing, Self::Start, Self::Heard, Self::Drained];

    fn tag(self, run: u32) -> u32 {
        run << 2 | self as u32
    }

    /// And the run, but for its two highest bits.
    fn of(tag: u32) -> (Self, u32) {
        let asked = usize::try_from(tag & 3).map_or(Self::Nothing, |index| Self::ALL[index]);
        (asked, tag >> 2)
    }
}

/// One stream to the server, on a connection of its own.
struct Stream {
    socket: UnixStream,
    version: u16,
    channel: u32,
    run: u32,
    bytes: Vec<u8>,
    reader: Option<JoinHandle<()>>,
}

impl Stream {
    fn open(
        socket: UnixStream,
        cookie: &[u8],
        name: &str,
        shape: Shape,
        ear: Ear,
    ) -> Result<Self, Fault> {
        let io = |_: io::Error| Fault::ServerGone;
        socket.set_write_timeout(Some(PATIENCE)).map_err(io)?;
        let mut answers = BufReader::new(socket.try_clone().map_err(io)?);
        let mut stream = Self {
            socket,
            version: pa::MAX_VERSION,
            channel: 0,
            run: 0,
            bytes: Vec::new(),
            reader: None,
        };
        let until = Instant::now() + PATIENCE;

        let auth: AuthReply = stream.answer(
            &mut answers,
            until,
            &Command::Auth(AuthParams {
                version: pa::MAX_VERSION,
                supports_shm: false,
                supports_memfd: false,
                cookie: cookie.to_vec(),
            }),
        )?;
        if auth.version < OLDEST {
            return Err(Fault::Refused);
        }
        stream.version = auth.version.min(pa::MAX_VERSION);
        let mut about = pa::Props::new();
        // A name with a zero in it has no end.
        about.set(
            pa::Prop::ApplicationName,
            CString::new(name).unwrap_or_default(),
        );
        let _: SetClientNameReply =
            stream.answer(&mut answers, until, &Command::SetClientName(about))?;
        let made: CreatePlaybackStreamReply = stream.answer(
            &mut answers,
            until,
            &Command::CreatePlaybackStream(wanted(shape)),
        )?;
        stream.channel = made.channel;

        // From here on silence is no fault: a paused stream has nothing to say. The core counts how long an answer is out.
        stream.socket.set_read_timeout(None).map_err(io)?;
        let frame = shape.channels() * SAMPLE;
        let mut told = Told {
            ear,
            answers,
            version: stream.version,
            channel: made.channel,
            shape,
            frame: u64::try_from(frame).unwrap_or(u64::MAX),
            rest: 0,
            start: (0, 0),
        };
        told.requested(made.requested_bytes);
        let reader = thread::Builder::new()
            .name("native-sound-server".to_owned())
            .spawn(move || told.listen())
            .map_err(|_| Fault::Broken)?;
        stream.reader = Some(reader);
        Ok(stream)
    }

    /// Sends this and waits for its answer, while nothing else is out.
    fn answer<T: CommandReply>(
        &mut self,
        answers: &mut BufReader<UnixStream>,
        until: Instant,
        command: &Command,
    ) -> Result<T, Fault> {
        self.send(Asked::Nothing, command)?;
        for _ in 0..MOST_BESIDE {
            // No time left is an error of its own, as a timeout of zero is.
            let left = until.saturating_duration_since(Instant::now());
            let message = self
                .socket
                .set_read_timeout(Some(left))
                .and_then(|()| message(answers))
                .map_err(|_| Fault::ServerGone)?;
            let mut rest = Cursor::new(message.as_slice());
            match Command::read_tag_prefixed(&mut rest, self.version) {
                Ok((_, Command::Reply)) => {
                    return TagStructReader::new(&mut rest, self.version)
                        .read()
                        .map_err(|_| Fault::Refused);
                }
                Ok((_, Command::Error(_))) => return Err(Fault::Refused),
                // News of what isn't asked about.
                Ok(_) | Err(_) => {}
            }
        }
        Err(Fault::Refused)
    }

    fn send(&mut self, asked: Asked, command: &Command) -> Result<(), Fault> {
        self.bytes.clear();
        let mut bytes = Cursor::new(std::mem::take(&mut self.bytes));
        let written =
            pa::write_command_message(&mut bytes, asked.tag(self.run), command, self.version);
        self.bytes = bytes.into_inner();
        written.map_err(|_| Fault::Broken)?;
        // Whole, or not at all: after a part of a message the server understands nothing any more.
        self.socket
            .write_all(&self.bytes)
            .map_err(|_| Fault::ServerGone)
    }

    fn ask_for(&mut self, asked: Asked) -> Result<(), Fault> {
        let params = LatencyParams {
            channel: self.channel,
            now: SystemTime::now(),
        };
        self.send(asked, &Command::GetPlaybackLatency(params))
    }
}

/// What a stream is asked to be: paused, on whichever way out the person chose, and as loud as they left this program.
fn wanted(shape: Shape) -> PlaybackStreamParams {
    let bytes = shape.frames(AHEAD) * u64::try_from(shape.channels() * SAMPLE).unwrap_or(1);
    PlaybackStreamParams {
        sample_spec: SampleSpec {
            format: SampleFormat::Float32Le,
            channels: if shape.channels() == 1 { 1 } else { 2 },
            sample_rate: shape.rate(),
        },
        channel_map: if shape.channels() == 1 {
            ChannelMap::mono()
        } else {
            ChannelMap::stereo()
        },
        // The greatest number stands for the server's own choice.
        buffer_attr: BufferAttr {
            target_length: u32::try_from(bytes).unwrap_or(u32::MAX),
            max_length: u32::MAX,
            pre_buffering: u32::MAX,
            minimum_request_length: u32::MAX,
            ..BufferAttr::default()
        },
        flags: StreamFlags {
            start_corked: true,
            adjust_latency: true,
            ..StreamFlags::default()
        },
        ..PlaybackStreamParams::default()
    }
}

impl Output for Stream {
    fn write(&mut self, samples: &[f32]) -> Result<(), Fault> {
        for samples in samples.chunks(CHUNK / SAMPLE) {
            self.bytes.clear();
            self.bytes
                .extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
            let head = pa::Descriptor {
                length: u32::try_from(self.bytes.len()).unwrap_or(0),
                channel: self.channel,
                offset: 0,
                flags: pa::DescriptorFlags::empty(),
            };
            let mut message = [0; pa::DESCRIPTOR_SIZE];
            pa::encode_descriptor(&mut message, &head);
            self.socket
                .write_all(&message)
                .and_then(|()| self.socket.write_all(&self.bytes))
                .map_err(|_| Fault::ServerGone)?;
        }
        Ok(())
    }

    fn run(&mut self, runs: bool) -> Result<(), Fault> {
        let params = CorkStreamParams {
            channel: self.channel,
            cork: !runs,
        };
        self.send(Asked::Nothing, &Command::CorkPlaybackStream(params))
    }

    fn flush(&mut self, run: u32) -> Result<(), Fault> {
        self.run = run;
        self.send(Asked::Nothing, &Command::FlushPlaybackStream(self.channel))?;
        // What is written next begins where the server's count stands now, since it takes messages in their order.
        self.ask_for(Asked::Start)
    }

    fn finish(&mut self) -> Result<(), Fault> {
        self.send(Asked::Drained, &Command::DrainPlaybackStream(self.channel))
    }

    fn ask(&mut self) -> Result<(), Fault> {
        self.ask_for(Asked::Heard)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // This ends the reader's read, and with the connection the server ends the stream. One that is closed already is as
        // good.
        let _ = self.socket.shutdown(Shutdown::Both);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

/// One message to us: the bytes after its head. Those of sound, which a server doesn't send to a player, are left out.
fn message(from: &mut impl Read) -> io::Result<Vec<u8>> {
    loop {
        let head = pa::read_descriptor(from).map_err(|error| match error {
            ProtocolError::Io(error) => error,
            _ => ErrorKind::InvalidData.into(),
        })?;
        if head.length > LONGEST_MESSAGE {
            return Err(ErrorKind::InvalidData.into());
        }
        let length = usize::try_from(head.length).map_err(|_| ErrorKind::InvalidData)?;
        let mut bytes = vec![0; length];
        from.read_exact(&mut bytes)?;
        if head.channel == u32::MAX {
            return Ok(bytes);
        }
    }
}

/// The reader's side of a stream.
struct Told {
    ear: Ear,
    answers: BufReader<UnixStream>,
    version: u16,
    channel: u32,
    shape: Shape,
    /// The bytes of a frame, and what was asked for beyond whole ones.
    frame: u64,
    rest: u64,
    /// The run that plays, and where the server's count stood as it began, in bytes.
    start: (u32, i64),
}

impl Told {
    fn listen(mut self) {
        // Its end is the socket's: the server's, or ours when the stream is dropped, whose ear nobody hears any more.
        while let Ok(message) = message(&mut self.answers) {
            if self.hear(&message).is_none() {
                break;
            }
        }
        self.ear.gone(Fault::ServerGone);
    }

    /// `None` where the stream is over.
    fn hear(&mut self, message: &[u8]) -> Option<()> {
        let mut rest = Cursor::new(message);
        // A message that this protocol's reader doesn't know is news of something else.
        let Ok((tag, command)) = Command::read_tag_prefixed(&mut rest, self.version) else {
            return Some(());
        };
        match command {
            Command::Request(request) if request.channel == self.channel => {
                self.requested(request.length);
            }
            Command::PlaybackStreamKilled(channel) if channel == self.channel => return None,
            // Whatever it was about, this stream isn't as the player thinks any more.
            Command::Error(_) => return None,
            Command::Reply => match Asked::of(tag) {
                (Asked::Nothing, _) => {}
                (Asked::Drained, run) => self.ear.drained(run),
                (asked, run) => {
                    let mut answer = TagStructReader::new(&mut rest, self.version);
                    let at: PlaybackLatency = answer.read().ok()?;
                    if asked == Asked::Start {
                        self.start = (run, at.write_offset);
                    } else {
                        self.heard(run, &at);
                    }
                }
            },
            _ => {}
        }
        Some(())
    }

    fn requested(&mut self, bytes: u32) {
        let bytes = self.rest + u64::from(bytes);
        self.rest = bytes % self.frame;
        self.ear.wants(bytes / self.frame);
    }

    fn heard(&self, run: u32, at: &PlaybackLatency) {
        let start = if run == self.start.0 { self.start.1 } else { 0 };
        let taken = u64::try_from(at.read_offset.saturating_sub(start)).unwrap_or(0) / self.frame;
        // What the server has taken isn't heard until it is through the device.
        let late = self.shape.frames(Duration::from_micros(at.sink_usec));
        self.ear
            .heard(run, taken.saturating_sub(late), Instant::now());
    }
}
