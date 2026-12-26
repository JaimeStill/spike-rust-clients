//! What the program and its helper say to each other, over one socket: a head of [`HEAD`] bytes, and then as many as it
//! names. Numbers have their lowest byte first.
//!
//! What the helper says is a stranger's, since it reads a stranger's file: [`Head::of`] refuses a length before a byte of
//! it is taken, and [`Said::of`] all that makes no sense.

use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use crate::{Colours, Frame, Kind, Matrix, Turn};

/// The version of all this. Both sides are built together, and one that says another isn't talked to.
pub const VERSION: u32 = 5;
/// What the helper is started with where it is only to say which kinds it decodes, and there is no file.
pub const KINDS: &str = "kinds";
/// The bytes before each message's own.
pub const HEAD: usize = 32;
/// How many pictures the helper may send ahead, and how many pieces of sound.
pub const AHEAD: Credit = Credit {
    pictures: 4,
    pieces: 32,
};
/// The sound's samples a second, of two channels, whatever the file has.
pub const RATE: u32 = 48_000;
/// The most frames of sound in one piece: a tenth of a second.
pub const LONGEST_PIECE: usize = 4_800;
/// The longest name that is said of a decoder that is missing, in bytes.
pub const LONGEST_NAME: usize = 200;

/// The bytes of one frame of sound: two channels of 32 bits.
const FRAME: usize = 8;
/// What a picture's facts take, after its pixels.
const FACTS: usize = 20;
/// The most that [`Said::Ready`] takes.
const LONGEST_READY: usize = 10 + 2 * (4 + 2 * LONGEST_NAME);

/// How much the helper may send.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Credit {
    /// Pictures.
    pub pictures: u32,
    /// Pieces of sound.
    pub pieces: u32,
}

/// What a file has of one kind, and whether it can be played.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Track {
    /// It has none.
    #[default]
    None,
    /// It has one, and it comes.
    Plays,
    /// It has one, and nothing here decodes it.
    Lacks(Lack),
}

/// A decoder that the helper didn't find.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lack {
    /// What it would decode, such as `video/x-h264`.
    pub kind: String,
    /// GStreamer's words for it.
    pub name: String,
}

/// Why the helper gives up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The kernel can't confine it.
    Unconfined,
    /// GStreamer's own set of plugins isn't there.
    NoPlugins,
    /// They are in no folder that it knows.
    NotFound,
    /// It knows no such file.
    UnknownKind,
    /// What it reads makes no sense.
    Damaged,
    /// Its picture is larger than [`LARGEST`](crate::LARGEST).
    TooLarge,
    /// Neither picture nor sound has a decoder.
    /// Nothing of it plays: this is missing for its picture, or for all of it, and this for its sound.
    NoDecoder(Lack, Option<Lack>),
    /// It has no reader for such a file, whatever the system has.
    NotPlayed,
}

/// What the helper says. All but the first two carry the number of the seek that they answer, zero before the first.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// The first of all: its [`VERSION`]. It is confined by now, or says next that it can't be.
    Hello(u32),
    /// What the file has.
    Ready {
        /// How long it is, where the file says so.
        length: Option<Duration>,
        /// Its picture.
        picture: Track,
        /// Its sound.
        sound: Track,
    },
    /// The next picture.
    Picture(u32, Frame),
    /// The next sound: its place, and its samples at [`RATE`], left and right side by side.
    Sound(u32, Duration, Vec<f32>),
    /// No more pictures come.
    PicturesEnd(u32),
    /// No more sound comes.
    SoundEnd(u32),
    /// It gives up.
    Failed(Why),
    /// Which kinds are decoded here: the whole answer to [`KINDS`].
    Kinds(Vec<Kind>),
}

/// What the helper is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// To go on from this place, under this number, with [`AHEAD`] anew.
    Seek(u32, Duration),
    /// To send so many more under this number.
    More(u32, Credit),
}

/// The head of a message, whose length is one that such a message may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    kind: u32,
    number: u32,
    at: u64,
    lasts: u64,
    length: u32,
    more: u32,
}

const HELLO: u32 = 1;
const READY: u32 = 2;
const PICTURE: u32 = 3;
const SOUND: u32 = 4;
const PICTURES_END: u32 = 5;
const SOUND_END: u32 = 6;
const FAILED: u32 = 7;
const SEEK: u32 = 8;
const MORE: u32 = 9;
const DECODES: u32 = 10;

fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

impl Head {
    fn new(kind: u32, number: u32) -> Self {
        Self {
            kind,
            number,
            at: 0,
            lasts: 0,
            length: 0,
            more: 0,
        }
    }

    /// Reads one, or `None` where no helper says so.
    pub fn of(bytes: &[u8; HEAD]) -> Option<Self> {
        let mut words = Words(bytes);
        let head = Self {
            kind: words.u32()?,
            number: words.u32()?,
            at: words.u64()?,
            lasts: words.u64()?,
            length: words.u32()?,
            more: words.u32()?,
        };
        let longest = match head.kind {
            PICTURE => Frame::bytes((crate::WIDEST, crate::LARGEST_HEIGHT))? + FACTS,
            SOUND => LONGEST_PIECE * FRAME,
            READY => LONGEST_READY,
            FAILED => LONGEST_READY,
            HELLO | PICTURES_END | SOUND_END | DECODES => 0,
            _ => return None,
        };
        (head.length() <= longest).then_some(head)
    }

    /// Whether a picture follows it.
    pub fn is_picture(&self) -> bool {
        self.kind == PICTURE
    }

    /// How many bytes follow it.
    pub fn length(&self) -> usize {
        self.length as usize
    }

    fn write(self, to: &mut impl Write) -> io::Result<()> {
        let mut bytes = Vec::with_capacity(HEAD);
        bytes.extend(self.kind.to_le_bytes());
        bytes.extend(self.number.to_le_bytes());
        bytes.extend(self.at.to_le_bytes());
        bytes.extend(self.lasts.to_le_bytes());
        bytes.extend(self.length.to_le_bytes());
        bytes.extend(self.more.to_le_bytes());
        to.write_all(&bytes)
    }
}

/// Bytes that are read from their beginning.
struct Words<'a>(&'a [u8]);

impl Words<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*first)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|it| it[0])
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    /// A name, of which nothing but letters, digits and marks is kept.
    fn name(&mut self) -> Option<String> {
        let length = usize::from(u16::from_le_bytes(self.take()?));
        if length > LONGEST_NAME {
            return None;
        }
        let (name, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        let name = std::str::from_utf8(name).ok()?;
        Some(name.chars().filter(|it| !it.is_control()).collect())
    }

    fn lack(&mut self) -> Option<Lack> {
        Some(Lack {
            kind: self.name()?,
            name: self.name()?,
        })
    }

    fn track(&mut self) -> Option<Track> {
        match self.u8()? {
            0 => Some(Track::None),
            1 => Some(Track::Plays),
            2 => self.lack().map(Track::Lacks),
            _ => None,
        }
    }
}

fn put_name(name: &str, to: &mut Vec<u8>) {
    let mut end = name.len().min(LONGEST_NAME);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    #[expect(clippy::cast_possible_truncation, reason = "at the most LONGEST_NAME")]
    to.extend((end as u16).to_le_bytes());
    to.extend(&name.as_bytes()[..end]);
}

fn put_lack(lack: &Lack, to: &mut Vec<u8>) {
    put_name(&lack.kind, to);
    put_name(&lack.name, to);
}

fn put_track(track: &Track, to: &mut Vec<u8>) {
    match track {
        Track::None => to.push(0),
        Track::Plays => to.push(1),
        Track::Lacks(lack) => {
            to.push(2);
            put_lack(lack, to);
        }
    }
}

impl Said {
    /// Reads one from its head and all the bytes that its head named.
    pub fn of(head: Head, mut body: Arc<Vec<u8>>) -> Option<Self> {
        if body.len() != head.length() {
            return None;
        }
        let number = head.number;
        match head.kind {
            HELLO => Some(Self::Hello(number)),
            READY => {
                let mut words = Words(&body);
                let length = match words.u64()? {
                    u64::MAX => None,
                    nanos => Some(Duration::from_nanos(nanos)),
                };
                let (picture, sound) = (words.track()?, words.track()?);
                Some(Self::Ready {
                    length,
                    picture,
                    sound,
                })
            }
            PICTURE => {
                let own = Arc::get_mut(&mut body)?;
                let facts = own.split_off(own.len().checked_sub(FACTS)?);
                let mut words = Words(&facts);
                let size = (words.u32()?, words.u32()?);
                let pixel = (words.u32()?, words.u32()?);
                let (turn, matrix, is_full, is_hdr) =
                    (words.u8()?, words.u8()?, words.u8()?, words.u8()?);
                let is_whole = Frame::bytes(size)? == body.len();
                let is_shaped = |side| (1..=0xFFFF).contains(&side);
                if !is_whole || !is_shaped(pixel.0) || !is_shaped(pixel.1) || turn > 7 {
                    return None;
                }
                let matrix = match matrix {
                    0 => Matrix::Bt601,
                    1 => Matrix::Bt709,
                    2 => Matrix::Bt2020,
                    _ => return None,
                };
                let frame = Frame {
                    at: Duration::from_nanos(head.at),
                    lasts: Duration::from_nanos(head.lasts),
                    size,
                    pixel,
                    turn: Turn {
                        quarters: turn & 3,
                        is_mirrored: turn & 4 != 0,
                    },
                    colours: Colours {
                        matrix,
                        is_full: is_full != 0,
                        is_hdr: is_hdr != 0,
                    },
                    pixels: body,
                };
                Some(Self::Picture(number, frame))
            }
            SOUND => {
                let (samples, rest) = body.as_chunks::<4>();
                if !rest.is_empty() || samples.is_empty() || samples.len() % 2 != 0 {
                    return None;
                }
                let samples = samples.iter().copied().map(f32::from_le_bytes).collect();
                Some(Self::Sound(number, Duration::from_nanos(head.at), samples))
            }
            PICTURES_END => Some(Self::PicturesEnd(number)),
            SOUND_END => Some(Self::SoundEnd(number)),
            FAILED => {
                let mut words = Words(&body);
                Some(Self::Failed(match words.u8()? {
                    0 => Why::Unconfined,
                    1 => Why::NoPlugins,
                    2 => Why::UnknownKind,
                    3 => Why::Damaged,
                    4 => {
                        let first = words.lack()?;
                        let sound = match words.u8()? {
                            0 => None,
                            1 => Some(words.lack()?),
                            _ => return None,
                        };
                        Why::NoDecoder(first, sound)
                    }
                    6 => Why::NotPlayed,
                    7 => Why::NotFound,
                    5 => Why::TooLarge,
                    _ => return None,
                }))
            }
            DECODES => {
                let is_there = |at: usize| number >> at & 1 == 1;
                let has = (0..).zip(Kind::ALL).filter(|(at, _)| is_there(*at));
                (number >> Kind::ALL.len() == 0).then(|| Self::Kinds(has.map(|it| it.1).collect()))
            }
            _ => None,
        }
    }

    /// Says it: the helper's part.
    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        let with = |mut head: Head, body: &[u8], to: &mut dyn Write| {
            head.length = u32::try_from(body.len()).map_err(io::Error::other)?;
            head.write(&mut &mut *to)?;
            to.write_all(body)
        };
        match self {
            Self::Hello(version) => with(Head::new(HELLO, *version), &[], to),
            Self::Ready {
                length,
                picture,
                sound,
            } => {
                let mut body = length.map_or(u64::MAX, nanos).to_le_bytes().to_vec();
                put_track(picture, &mut body);
                put_track(sound, &mut body);
                with(Head::new(READY, 0), &body, to)
            }
            Self::Picture(number, frame) => {
                let length = u32::try_from(frame.pixels.len() + FACTS).map_err(io::Error::other)?;
                let head = Head {
                    at: nanos(frame.at),
                    lasts: nanos(frame.lasts),
                    length,
                    ..Head::new(PICTURE, *number)
                };
                head.write(to)?;
                to.write_all(&frame.pixels)?;
                let mut facts = Vec::with_capacity(FACTS);
                for word in [frame.size.0, frame.size.1, frame.pixel.0, frame.pixel.1] {
                    facts.extend(word.to_le_bytes());
                }
                facts.push(frame.turn.quarters & 3 | u8::from(frame.turn.is_mirrored) << 2);
                facts.push(match frame.colours.matrix {
                    Matrix::Bt601 => 0,
                    Matrix::Bt709 => 1,
                    Matrix::Bt2020 => 2,
                });
                facts.push(u8::from(frame.colours.is_full));
                facts.push(u8::from(frame.colours.is_hdr));
                to.write_all(&facts)
            }
            Self::Sound(number, at, samples) => {
                let head = Head {
                    at: nanos(*at),
                    ..Head::new(SOUND, *number)
                };
                let body: Vec<u8> = samples.iter().flat_map(|it| it.to_le_bytes()).collect();
                with(head, &body, to)
            }
            Self::PicturesEnd(number) => with(Head::new(PICTURES_END, *number), &[], to),
            Self::SoundEnd(number) => with(Head::new(SOUND_END, *number), &[], to),
            Self::Failed(why) => {
                let mut body = Vec::new();
                match why {
                    Why::Unconfined => body.push(0),
                    Why::NoPlugins => body.push(1),
                    Why::UnknownKind => body.push(2),
                    Why::Damaged => body.push(3),
                    Why::TooLarge => body.push(5),
                    Why::NotPlayed => body.push(6),
                    Why::NotFound => body.push(7),
                    Why::NoDecoder(first, sound) => {
                        body.push(4);
                        put_lack(first, &mut body);
                        body.push(u8::from(sound.is_some()));
                        if let Some(sound) = sound {
                            put_lack(sound, &mut body);
                        }
                    }
                }
                with(Head::new(FAILED, 0), &body, to)
            }
            Self::Kinds(has) => {
                let own = Kind::ALL.iter().map(|kind| has.contains(kind));
                let number = own
                    .rev()
                    .fold(0, |all, is_there| all << 1 | u32::from(is_there));
                with(Head::new(DECODES, number), &[], to)
            }
        }
    }
}

impl Asked {
    /// Reads one, or `None` where nobody asks so: the helper's part.
    pub fn of(bytes: &[u8; HEAD]) -> Option<Self> {
        let mut words = Words(bytes);
        let (kind, number) = (words.u32()?, words.u32()?);
        let (at, pictures, pieces) = (words.u64()?, words.u32()?, words.u32()?);
        match kind {
            SEEK => Some(Self::Seek(number, Duration::from_nanos(at))),
            MORE => Some(Self::More(number, Credit { pictures, pieces })),
            _ => None,
        }
    }

    /// It, as it is sent.
    pub fn bytes(self) -> [u8; HEAD] {
        let (kind, number, at, credit) = match self {
            Self::Seek(number, to) => (SEEK, number, nanos(to), Credit::default()),
            Self::More(number, credit) => (MORE, number, 0, credit),
        };
        let mut bytes = [0; HEAD];
        let words = [
            &kind.to_le_bytes()[..],
            &number.to_le_bytes(),
            &at.to_le_bytes(),
            &credit.pictures.to_le_bytes(),
            &credit.pieces.to_le_bytes(),
        ];
        for (to, from) in bytes.iter_mut().zip(words.into_iter().flatten()) {
            *to = *from;
        }
        bytes
    }
}
