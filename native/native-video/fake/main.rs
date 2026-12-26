//! A helper that decodes nothing. Its file says what it is to do: a word, and how many milliseconds it is long. It sends
//! a picture each 40 ms whose brightness is its number, and sound whose samples count from 0 to 0.99 with the
//! hundredths of a second; or it does wrong.

#![allow(
    clippy::unwrap_used,
    reason = "what the tests start may fail as it likes"
)]
#![allow(
    clippy::disallowed_methods,
    reason = "no library runs here that has something to do at the end"
)]

#[cfg(target_os = "linux")]
fn main() {
    fake::run();
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
mod fake {
    use std::io::{ErrorKind, Read as _, Write as _};
    use std::os::fd::AsFd as _;
    use std::os::unix::net::UnixStream;
    use std::process::exit;
    use std::sync::Arc;
    use std::time::Duration;

    use native_video::wire::{
        AHEAD, Asked, Credit, HEAD, KINDS, Lack, RATE, Said, Track, VERSION, Why,
    };
    use native_video::{Colours, Frame, Kind, Turn};

    const EACH: u64 = 40;
    /// The milliseconds of one piece of sound.
    const PIECE: u64 = 100;

    pub fn run() {
        native_lifecycle::child::begin();
        if std::env::args().nth(1).as_deref() == Some(KINDS) {
            return kinds();
        }
        let mut said = String::new();
        std::io::stdin().read_to_string(&mut said).unwrap();
        let (does, length) = said.trim().split_once(' ').unwrap();
        let mut fake = Fake {
            socket: UnixStream::from(std::io::stdout().as_fd().try_clone_to_owned().unwrap()),
            length: length.parse().unwrap(),
            number: 0,
            at: (0, 0),
            ended: (false, false),
            credit: AHEAD,
        };
        fake.play(does);
    }

    /// What it is to do is in the name that it was started by.
    fn kinds() {
        let socket = UnixStream::from(std::io::stdout().as_fd().try_clone_to_owned().unwrap());
        let say = |said: Said| said.write(&mut &socket).unwrap();
        let name = std::env::args().next().unwrap();
        let does = name.rsplit('-').next().unwrap();
        // It is given no file, and no more than for one.
        let mut held = String::new();
        std::io::stdin().read_to_string(&mut held).unwrap();
        let open = std::fs::read_dir("/proc/self/fd").unwrap().count();
        assert!(held.is_empty() && open == 5 && std::env::vars_os().count() == 0);
        match does {
            "unloaded" => exit(127),
            "mute" => return std::thread::sleep(Duration::from_secs(60)),
            "older" => return say(Said::Hello(VERSION - 1)),
            _ => say(Said::Hello(VERSION)),
        }
        match does {
            "unconfined" => say(Said::Failed(Why::Unconfined)),
            "bare" => say(Said::Failed(Why::NoPlugins)),
            "elsewhere" => say(Said::Failed(Why::NotFound)),
            "dies" => exit(1),
            "hangs" => std::thread::sleep(Duration::from_secs(60)),
            "strays" => say(Said::PicturesEnd(0)),
            _ => say(Said::Kinds(vec![Kind::Mp4, Kind::Av1])),
        }
    }

    struct Fake {
        socket: UnixStream,
        length: u64,
        number: u32,
        /// The milliseconds of the next picture and of the next sound.
        at: (u64, u64),
        ended: (bool, bool),
        credit: Credit,
    }

    fn lack(kind: &str) -> Track {
        Track::Lacks(Lack {
            kind: kind.to_owned(),
            name: "a decoder".to_owned(),
        })
    }

    impl Fake {
        fn say(&mut self, said: &Said) {
            // Who started it is gone.
            if said.write(&mut self.socket).is_err() {
                exit(0);
            }
        }

        fn play(&mut self, does: &str) {
            match does {
                "unloaded" => exit(127),
                "dies" => exit(1),
                "babbles" => return self.socket.write_all(&[b'?'; 640]).unwrap(),
                "mute" => return std::thread::sleep(Duration::from_secs(60)),
                "older" => self.say(&Said::Hello(VERSION - 1)),
                _ => self.say(&Said::Hello(VERSION)),
            }
            let failed = match does {
                "unconfined" => Some(Why::Unconfined),
                "bare" => Some(Why::NoPlugins),
                "elsewhere" => Some(Why::NotFound),
                "unknown" => Some(Why::UnknownKind),
                _ => None,
            };
            if let Some(why) = failed {
                self.say(&Said::Failed(why));
                return;
            }
            let (picture, sound) = match does {
                "silent" | "stops" => (Track::Plays, Track::None),
                "unheard" => (Track::Plays, lack("audio/mpeg")),
                "unseen" => (lack("video/x-h264"), Track::Plays),
                "neither" => (lack("video/x-h264"), Track::None),
                // What it was started with, told as what it lacks.
                "tells" => {
                    let variables = std::env::vars_os().count();
                    let arguments = std::env::args_os().count();
                    let open = std::fs::read_dir("/proc/self/fd").unwrap().count();
                    (
                        lack(&format!("{variables} {arguments} {open}")),
                        Track::None,
                    )
                }
                _ => (Track::Plays, Track::Plays),
            };
            self.ended = (picture != Track::Plays, sound != Track::Plays);
            self.say(&Said::Ready {
                length: Some(Duration::from_millis(self.length)),
                picture,
                sound,
            });
            match does {
                "floods" => loop {
                    self.picture();
                },
                "floods-sound" => loop {
                    self.sound();
                },
                "huge" => {
                    let mut head = [0; HEAD];
                    head[0] = 3;
                    head[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
                    self.socket.write_all(&head).unwrap();
                    // It holds on, so that nothing else ends it.
                    std::thread::sleep(Duration::from_secs(60));
                }
                "half" => {
                    self.socket.write_all(&[3; 7]).unwrap();
                    std::thread::sleep(Duration::from_secs(60));
                }
                "damaged" | "leaves" | "hangs" | "stops" => {
                    self.picture();
                    self.picture();
                    match does {
                        "damaged" => self.say(&Said::Failed(Why::Damaged)),
                        "leaves" => exit(1),
                        _ => std::thread::sleep(Duration::from_secs(60)),
                    }
                }
                _ => self.serve(does),
            }
        }

        /// Does as a helper does, until nobody asks any more.
        fn serve(&mut self, does: &str) {
            let short = if does == "short-sound" {
                self.length / 2
            } else {
                self.length
            };
            loop {
                if !self.ended.0 && self.at.0 >= self.length {
                    self.ended.0 = true;
                    self.say(&Said::PicturesEnd(self.number));
                }
                if !self.ended.1 && self.at.1 >= short {
                    self.ended.1 = true;
                    self.say(&Said::SoundEnd(self.number));
                }
                // One reader takes both from the file, in its order: what waits for room keeps the other back.
                let is_in_order = does == "in-order";
                let (next, sound) = self.at;
                let shows = !self.ended.0
                    && self.credit.pictures > 0
                    && (!is_in_order || self.ended.1 || next <= sound);
                let sounds = !self.ended.1
                    && self.credit.pieces > 0
                    && does != "soundless"
                    && (!is_in_order || self.ended.0 || sound < next);
                if shows {
                    self.credit.pictures -= 1;
                    self.picture();
                }
                if sounds {
                    self.credit.pieces -= 1;
                    self.sound();
                }
                self.hear(does, !shows && !sounds);
            }
        }

        fn hear(&mut self, does: &str, waits: bool) {
            let mut bytes = [0; HEAD];
            self.socket.set_nonblocking(!waits).unwrap();
            let read = self.socket.read(&mut bytes);
            self.socket.set_nonblocking(false).unwrap();
            match read {
                Err(error) if error.kind() == ErrorKind::WouldBlock => return,
                Ok(count) if count > 0 => self.socket.read_exact(&mut bytes[count..]).unwrap(),
                _ => exit(0),
            }
            match Asked::of(&bytes).unwrap() {
                Asked::Seek(number, to) => {
                    if does == "late" {
                        // What was on its way as the seek was asked.
                        while self.credit.pictures > 0 {
                            self.credit.pictures -= 1;
                            self.picture();
                        }
                    }
                    let to = u64::try_from(to.as_millis()).unwrap();
                    self.number = number;
                    self.at = (to / EACH * EACH, to / PIECE * PIECE);
                    self.ended = (does == "unseen", matches!(does, "silent" | "unheard"));
                    self.credit = AHEAD;
                }
                Asked::More(number, more) if number == self.number => {
                    self.credit.pictures += more.pictures;
                    self.credit.pieces += more.pieces;
                }
                Asked::More(..) => {}
            }
        }

        fn picture(&mut self) {
            let light = u8::try_from(self.at.0 / EACH % 256).unwrap();
            let frame = Frame {
                at: Duration::from_millis(self.at.0),
                lasts: Duration::from_millis(EACH),
                size: (3, 2),
                pixel: (4, 3),
                turn: Turn {
                    quarters: 3,
                    is_mirrored: true,
                },
                colours: Colours::unnamed(1_080),
                pixels: Arc::new([[light; 6].as_slice(), &[1, 2, 3, 4]].concat()),
            };
            self.at.0 += EACH;
            self.say(&Said::Picture(self.number, frame));
        }

        fn sound(&mut self) {
            let each = u64::from(RATE) / 1_000;
            let of = |frame: u64| {
                let hundredth = u8::try_from(frame / (each * 10) % 100).unwrap();
                f32::from(hundredth) / 100.0
            };
            let from = self.at.1 * each;
            let samples = (from..from + PIECE * each).flat_map(|it| [of(it); 2]);
            let said = Said::Sound(
                self.number,
                Duration::from_millis(self.at.1),
                samples.collect(),
            );
            self.at.1 += PIECE;
            self.say(&said);
        }
    }
}
