//! What a sound server may do to a player, by one that the test is: it speaks the protocol, and lies where it is told to.
//! That the real ones are understood is `pipewire`'s to show.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::io::{BufReader, Read as _, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use native_sound::{Decoder, Event, Fault, Player, State, System};
use pulseaudio::protocol as pa;

use crate::support::{wav, written};

/// Far longer than anything here takes.
const PATIENCE: Duration = Duration::from_secs(30);

/// A server's side of the one connection.
struct Server {
    socket: UnixStream,
    from: BufReader<UnixStream>,
}

/// What a player sends.
#[derive(Debug)]
#[expect(clippy::large_enum_variant, reason = "one lives at a time")]
enum Sent {
    Sound(Vec<u8>),
    Command(u32, pa::Command),
}

impl Server {
    /// `None` once the player is gone.
    fn next(&mut self) -> Option<Sent> {
        let head = pa::read_descriptor(&mut self.from).ok()?;
        let mut bytes = vec![0; usize::try_from(head.length).unwrap()];
        self.from.read_exact(&mut bytes).ok()?;
        if head.channel != u32::MAX {
            return Some(Sent::Sound(bytes));
        }
        let (tag, command) =
            pa::Command::read_tag_prefixed(&mut bytes.as_slice(), pa::MAX_VERSION).unwrap();
        Some(Sent::Command(tag, command))
    }

    fn reply(&mut self, tag: u32, reply: &impl pa::CommandReply) {
        pa::write_reply_message(&mut self.socket, tag, reply, pa::MAX_VERSION).unwrap();
    }

    fn say(&mut self, command: &pa::Command) {
        pa::write_command_message(&mut self.socket, u32::MAX, command, pa::MAX_VERSION).unwrap();
    }

    /// Answers until a stream is asked for, and gives its tag and the cookie that came before.
    fn greet(&mut self) -> (u32, Vec<u8>) {
        let mut cookie = Vec::new();
        loop {
            match self.next().unwrap() {
                Sent::Command(tag, pa::Command::Auth(auth)) => {
                    cookie = auth.cookie;
                    let reply = pa::AuthReply {
                        version: pa::MAX_VERSION,
                        ..Default::default()
                    };
                    self.reply(tag, &reply);
                }
                Sent::Command(tag, pa::Command::SetClientName(_)) => {
                    self.reply(tag, &pa::SetClientNameReply { client_id: 1 });
                }
                Sent::Command(tag, pa::Command::CreatePlaybackStream(params)) => {
                    assert!(params.flags.start_corked);
                    return (tag, cookie);
                }
                sent => panic!("{sent:?}"),
            }
        }
    }

    /// Opens a stream that takes so many bytes at once.
    fn open(&mut self, bytes: u32) -> Vec<u8> {
        let (tag, cookie) = self.greet();
        let reply = pa::CreatePlaybackStreamReply {
            channel: 7,
            requested_bytes: bytes,
            ..Default::default()
        };
        self.reply(tag, &reply);
        cookie
    }

    /// Sends a message of so many bytes, which says nothing.
    fn junk(&mut self, length: u32) {
        let head = pa::Descriptor {
            length,
            channel: u32::MAX,
            offset: 0,
            flags: pa::DescriptorFlags::empty(),
        };
        pa::write_descriptor(&mut self.socket, &head).unwrap();
        let bytes = vec![0; usize::try_from(length).unwrap()];
        self.socket.write_all(&bytes).unwrap();
    }

    /// Asks for ever more until all has come, after so many bytes that were asked for before, and gives what came.
    fn play(&mut self, mut asked: usize) -> Vec<u8> {
        let mut heard = Vec::new();
        let mut more = 3;
        loop {
            self.say(&pa::Command::Request(pa::Request {
                channel: 7,
                length: more,
            }));
            // Another stream's, and not to be counted.
            self.say(&pa::Command::Request(pa::Request {
                channel: 3,
                length: 1 << 20,
            }));
            asked += usize::try_from(more).unwrap();
            more = 7_777;
            loop {
                match self.next().unwrap() {
                    Sent::Sound(bytes) => {
                        heard.extend(bytes);
                        assert!(heard.len() <= asked, "{} of {asked}", heard.len());
                        break;
                    }
                    Sent::Command(tag, pa::Command::DrainPlaybackStream(7)) => {
                        pa::write_ack_message(&mut self.socket, tag).unwrap();
                        self.wait();
                        return heard;
                    }
                    Sent::Command(tag, pa::Command::GetPlaybackLatency(_)) => {
                        let at = i64::try_from(heard.len()).unwrap();
                        self.reply(tag, &latency(at / 2, at));
                    }
                    Sent::Command(tag, _) => {
                        pa::write_ack_message(&mut self.socket, tag).unwrap();
                    }
                }
            }
        }
    }

    /// Says nothing more, and waits until the player is gone.
    fn wait(&mut self) {
        while self.next().is_some() {}
    }
}

/// A sound of a second, on a server that does this.
struct Bench<T> {
    player: Player,
    events: Receiver<Event>,
    server: thread::JoinHandle<T>,
}

/// A path for a socket, of its own each time.
fn socket() -> PathBuf {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("sound-{}-{count}", std::process::id()))
}

fn bench<T: Send + 'static>(
    cookie: Option<PathBuf>,
    serve: impl FnOnce(&mut Server) -> T + Send + 'static,
) -> Bench<T> {
    let path = socket();
    let listener = UnixListener::bind(&path).unwrap();
    let address = path.clone();
    let server = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        std::fs::remove_file(path).unwrap();
        let from = BufReader::new(socket.try_clone().unwrap());
        serve(&mut Server { socket, from })
    });
    let (player, events) = player(System::new("test").at(address, cookie));
    Bench {
        player,
        events,
        server,
    }
}

fn player(system: System) -> (Player, Receiver<Event>) {
    let sound = Decoder::at(&written("server.wav", &wav(48_000, 48_000).0)).unwrap();
    let (tell, events) = mpsc::channel();
    let player = Player::new(sound, system, move |event| {
        let _ = tell.send(event);
    });
    let player = player.unwrap();
    player.play();
    (player, events)
}

impl<T> Bench<T> {
    fn event(&self) -> Event {
        self.events.recv_timeout(PATIENCE).unwrap()
    }
}

#[test]
fn no_socket_and_a_socket_nobody_listens_to_are_no_server() {
    let (_player, events) = player(System::new("test").at(socket(), None));
    assert_eq!(
        events.recv_timeout(PATIENCE),
        Ok(Event::Failed(Fault::NoServer))
    );
    let left = socket();
    drop(UnixListener::bind(&left).unwrap());
    let (_player, events) = player(System::new("test").at(left.clone(), None));
    assert_eq!(
        events.recv_timeout(PATIENCE),
        Ok(Event::Failed(Fault::NoServer))
    );
    std::fs::remove_file(left).unwrap();
}

#[test]
fn a_cookie_is_always_of_256_bytes() {
    let whole: Vec<u8> = (0..=255).collect();
    let long = [whole.clone(), vec![9; 5_000]].concat();
    for (file, sent) in [
        (None, vec![0; 256]),
        (Some(written("missing", b"")), vec![0; 256]),
        (Some(written("whole", &whole)), whole.clone()),
        (Some(written("long", &long)), whole.clone()),
    ] {
        let bench = bench(file.as_deref().map(Into::into), |server| server.greet().1);
        assert_eq!(bench.server.join().unwrap(), sent);
    }
}

#[test]
fn a_server_that_closes_refuses_or_ends_the_stream_is_told_as_what_it_did() {
    let closes = bench(None, |_| ());
    assert_eq!(closes.event(), Event::Failed(Fault::ServerGone));
    let refuses = bench(None, |server| {
        let (tag, _) = server.greet();
        pa::write_error(&mut server.socket, tag, &pa::PulseError::AccessDenied).unwrap();
        server.wait();
    });
    assert_eq!(refuses.event(), Event::Failed(Fault::Refused));
    let kills = bench(None, |server| {
        server.open(9_600);
        server.say(&pa::Command::PlaybackStreamKilled(3));
        assert!(
            server.next().is_some(),
            "another stream's end isn't this one's"
        );
        server.say(&pa::Command::PlaybackStreamKilled(7));
        server.wait();
    });
    assert_eq!(kills.event(), Event::Failed(Fault::ServerGone));
    kills.server.join().unwrap();
}

#[test]
fn a_server_that_never_answers_is_gone_within_seconds_whenever_it_falls_silent() {
    let begin = Instant::now();
    let at_once = bench(None, Server::wait);
    let later = bench(None, |server| {
        server.open(9_600);
        server.wait();
    });
    // One that takes nothing of what it asked for.
    let full = bench(None, |server| {
        server.open(u32::MAX);
        thread::sleep(PATIENCE);
    });
    for bench in [&at_once, &later] {
        assert_eq!(bench.event(), Event::Failed(Fault::ServerGone));
    }
    assert_eq!(full.event(), Event::Failed(Fault::ServerGone));
    assert!(begin.elapsed() >= Duration::from_secs(2));
}

#[test]
fn a_server_that_talks_of_other_things_instead_of_answering_has_no_longer() {
    let begin = Instant::now();
    let bench = bench(None, move |server| {
        server.greet();
        // Its last word is far later than it may take, and none is later after the one before than a silence may last.
        for _ in 0..40 {
            server.say(&pa::Command::PlaybackStreamKilled(3));
            thread::sleep(Duration::from_millis(500));
            if begin.elapsed() > Duration::from_secs(18) {
                break;
            }
        }
    });
    assert_eq!(bench.event(), Event::Failed(Fault::ServerGone));
    assert!(
        begin.elapsed() < Duration::from_secs(15),
        "{:?}",
        begin.elapsed()
    );
}

#[test]
fn a_player_is_dropped_at_once_though_the_server_is_silent() {
    let bench = bench(None, Server::wait);
    thread::sleep(Duration::from_millis(50));
    let begin = Instant::now();
    drop(bench.player);
    // Its thread waits for the server three seconds, and nobody waits for the thread.
    assert!(begin.elapsed() < Duration::from_secs(1));
    bench.server.join().unwrap();
}

#[test]
fn a_message_that_is_longer_than_any_is_not_taken_though_all_of_it_comes() {
    let ends = |length: u32| {
        let bench = bench(None, move |server| {
            server.open(5);
            server.junk(length);
            // Else all is as it should be, so that nothing but the message can be the reason.
            server.play(5);
        });
        bench.event()
    };
    assert_eq!(ends(1 << 20), Event::Ended);
    assert_eq!(ends((1 << 20) + 1), Event::Failed(Fault::ServerGone));
}

#[test]
fn what_is_asked_comes_byte_for_byte_and_never_more_of_it() {
    let bench = bench(None, |server| {
        // Five bytes and then three: neither is a frame, and both are one.
        server.open(5);
        server.play(5)
    });
    assert_eq!(bench.event(), Event::Ended);
    assert_eq!(bench.player.now().state, State::Ended);
    drop(bench.player);
    let heard = bench.server.join().unwrap();
    let whole: Vec<u8> = wav(48_000, 48_000)
        .1
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    assert_eq!(heard, whole);
}

fn latency(read: i64, written: i64) -> pa::PlaybackLatency {
    pa::PlaybackLatency {
        sink_usec: 0,
        source_usec: 0,
        playing: true,
        local_time: std::time::UNIX_EPOCH,
        remote_time: std::time::UNIX_EPOCH,
        write_offset: written,
        read_offset: read,
        underrun_for: 0,
        playing_for: 0,
    }
}

/// The names of this process's threads that are ours.
#[cfg(target_os = "linux")]
fn threads() -> Vec<String> {
    let tasks = std::fs::read_dir("/proc/self/task").unwrap();
    let names =
        tasks.filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("comm")).ok());
    names
        .filter(|name| name.starts_with("native-sound"))
        .collect()
}

#[cfg(target_os = "linux")]
#[test]
fn a_dropped_player_closes_its_connection_and_leaves_no_thread_playing_or_paused() {
    for is_paused in [false, true] {
        let (tell, played) = mpsc::channel();
        let bench = bench(None, move |server| {
            server.open(9_600);
            while let Some(sent) = server.next() {
                if let Sent::Command(tag, pa::Command::GetPlaybackLatency(_)) = sent {
                    server.reply(tag, &latency(800, 9_600));
                    let _ = tell.send(());
                }
            }
        });
        played.recv_timeout(PATIENCE).unwrap();
        assert_eq!(threads().len(), 3, "its own, its file's and the server's");
        if is_paused {
            bench.player.pause();
            played.recv_timeout(PATIENCE).unwrap();
        }
        drop(bench.player);
        // The server's own read ends, so the connection did.
        bench.server.join().unwrap();
        let begin = Instant::now();
        while !threads().is_empty() {
            assert!(begin.elapsed() < PATIENCE, "{:?}", threads());
            thread::sleep(Duration::from_millis(1));
        }
    }
}
