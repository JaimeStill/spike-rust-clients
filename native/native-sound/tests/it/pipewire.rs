//! A player on a real sound server: PipeWire, in a sandbox with a way out that plays to nobody, and a recorder at it. The
//! sandbox has no sound device, no network and none of the person's sockets, so nothing here is ever heard.
//!
//! It needs the programs in [`TOOLS`]. Where one is missing, as on CI's machines, each test says so and shows nothing, and the
//! check counts it as left out: there, `server` holds what a server may do, by a server of our own. Where all are there, a
//! sandbox that doesn't start is a failed test.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use native_sound::{Decoder, Event, Fault, Now, Player, State, System};

use crate::support::wav;

/// Far longer than anything here takes.
const PATIENCE: Duration = Duration::from_secs(30);
/// Set within the sandbox.
const INSIDE: &str = "NATIVE_SOUND_INSIDE";

const TOOLS: [&str; 9] = [
    "bwrap",
    "dbus-daemon",
    "pacat",
    "pactl",
    "parec",
    "pipewire",
    "pipewire-pulse",
    "pkill",
    "wireplumber",
];

/// Says that this test showed nothing: here, and in the file that the check counts by.
fn left_out(name: &str, why: &str) {
    eprintln!("not run, and nothing shown: {why}");
    if let Some(to) = std::env::var_os("CHECK_LEFT_OUT") {
        let mut to = OpenOptions::new().append(true).open(to).unwrap();
        to.write_all(format!("{name}: {why}\n").as_bytes()).unwrap();
    }
}

/// Runs this test's body in the sandbox: once out here, which starts it there, and once in there.
fn sandboxed(name: &str, body: impl FnOnce()) {
    if std::env::var_os(INSIDE).is_some() {
        return body();
    }
    let missing: Vec<_> = TOOLS
        .into_iter()
        .filter(|tool| !Path::new("/usr/bin").join(tool).exists())
        .collect();
    if !missing.is_empty() {
        return left_out(
            &format!("native-sound pipewire::{name}"),
            &format!("{missing:?} is missing"),
        );
    }
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pipewire");
    let mut sandbox = Command::new("/usr/bin/bwrap");
    sandbox.args([
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--clearenv",
    ]);
    sandbox.args(["--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin"]);
    sandbox.args([
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
    ]);
    sandbox.args(["--ro-bind-try", "/etc/ld.so.cache", "/etc/ld.so.cache"]);
    sandbox.args([
        "--ro-bind",
        "/etc/passwd",
        "/etc/passwd",
        "--ro-bind",
        "/etc/group",
        "/etc/group",
    ]);
    sandbox.args([
        "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--dir", "/tmp/run",
    ]);
    sandbox.arg("--ro-bind").arg(own).arg("/own");
    sandbox
        .arg("--ro-bind")
        .arg(std::env::current_exe().unwrap())
        .arg("/it");
    for (key, value) in [
        ("PATH", "/usr/bin"),
        ("HOME", "/tmp"),
        ("XDG_RUNTIME_DIR", "/tmp/run"),
        ("XDG_CONFIG_HOME", "/own/config"),
        ("XDG_STATE_HOME", "/tmp/state"),
        ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/bus"),
        ("TMPDIR", "/tmp"),
        (INSIDE, "1"),
    ] {
        sandbox.args(["--setenv", key, value]);
    }
    let test = format!("pipewire::{name}");
    sandbox.args(["/own/inside.sh", "/it", "--exact", &test, "--nocapture"]);
    let output = sandbox.stdin(Stdio::null()).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    println!("{said}");
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}"
    );
}

/// The sweep, five seconds long, playing.
fn play(rate: u32) -> (Player, Receiver<Event>, Vec<f32>) {
    play_for(rate, i64::from(rate) * 5)
}

fn play_for(rate: u32, frames: i64) -> (Player, Receiver<Event>, Vec<f32>) {
    let (bytes, samples) = wav(rate, frames);
    let path = "/tmp/sweep.wav";
    std::fs::write(path, bytes).unwrap();
    let (tell, events) = mpsc::channel();
    let sound = Decoder::at(Path::new(path)).unwrap();
    let player = Player::new(sound, System::new("test"), move |event| {
        let _ = tell.send(event);
    });
    let player = player.unwrap();
    player.play();
    (player, events, samples)
}

fn until(player: &Player, what: &str, mut holds: impl FnMut(Now) -> bool) -> Now {
    let begin = Instant::now();
    let mut last = Duration::ZERO;
    loop {
        let now = player.now();
        if holds(now) {
            return now;
        }
        assert!(begin.elapsed() < PATIENCE, "never: {what}; {now:?}");
        // The place goes back by a seek alone, and none is made while this looks.
        assert!(now.place >= last, "back from {last:?} to {:?}", now.place);
        last = now.place;
        thread::sleep(Duration::from_millis(1));
    }
}

fn past(player: &Player, ms: u64) {
    until(player, "it gets there", |now| {
        now.place >= Duration::from_millis(ms)
    });
}

/// What the way out was given, as it was.
struct Recorder(Child);

impl Recorder {
    fn start() -> Self {
        let to = File::create("/tmp/heard").unwrap();
        let mut parec = Command::new("parec");
        parec.args([
            "--device=nowhere.monitor",
            "--format=float32le",
            "--rate=48000",
            "--channels=2",
            "--latency-msec=20",
            "--raw",
        ]);
        let recorder = Self(parec.stdout(to).spawn().unwrap());
        let begin = Instant::now();
        while std::fs::metadata("/tmp/heard").unwrap().len() == 0 {
            assert!(begin.elapsed() < PATIENCE, "the recorder hears nothing");
            thread::sleep(Duration::from_millis(5));
        }
        recorder
    }

    /// The frames that it heard, each as its two samples.
    fn stop(mut self) -> Vec<[f32; 2]> {
        // What is on its way still arrives.
        thread::sleep(Duration::from_millis(300));
        self.0.kill().unwrap();
        self.0.wait().unwrap();
        let bytes = std::fs::read("/tmp/heard").unwrap();
        let sample = |bytes: &[u8]| f32::from_le_bytes(bytes.try_into().unwrap());
        bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|frame| [sample(&frame[..4]), sample(&frame[4..])])
            .collect()
    }
}

/// The frames that the server takes at a time while the recorder listens.
const CYCLE: usize = 512;
/// More of these missed one after the other are a silence that the server isn't forgiven, and far less than a pause here.
const MOST_MISSED: usize = 8;

/// Whether each of these frames is heard as it is in the sound.
fn is_same(heard: &[[f32; 2]], sound: &[[f32; 2]], volume: f32) -> bool {
    heard.len() >= sound.len()
        && sound.iter().zip(heard).all(|(a, b)| {
            (a[0] * volume - b[0]).abs() < 1e-6 && (a[1] * volume - b[1]).abs() < 1e-6
        })
}

/// Where the sound begins to be heard, from a frame on, at this volume. Its first cycles may be ones that the server missed.
fn find(heard: &[[f32; 2]], from: usize, sound: &[[f32; 2]], volume: f32) -> Option<usize> {
    const ENOUGH: usize = 480;
    (0..MOST_MISSED).find_map(|missed| {
        let missed = missed * CYCLE;
        let sound = &sound.get(missed..missed + ENOUGH)?;
        let at = (from + missed..heard.len()).find(|&at| is_same(&heard[at..], sound, volume))?;
        Some(at - missed)
    })
}

/// How far on in the sound it is heard as it is there.
///
/// The sandbox's server has no priority over what else the machine does, as a person's has, and on a busy one it is late for a
/// cycle now and then. That is silence of whole cycles, after which the sound goes on: in its time, as only the recorder missed
/// it, or from where it was. `pacat` is recorded with the same gaps. What the player does wrong looks otherwise: a frame that it
/// leaves out leaves no silence, and one that it is late with has the server run dry, which [`dry`] counts.
fn followed(heard: &[[f32; 2]], sound: &[[f32; 2]], volume: f32) -> usize {
    let (mut at, mut own) = (0, 0);
    loop {
        let same = sound[own..].iter().zip(&heard[at..]);
        let same = same.take_while(|(a, b)| is_same(&[**b], &[**a], volume));
        let same = same.count();
        (at, own) = (at + same, own + same);
        let silent = heard[at..].iter().take_while(|it| **it == [0.0; 2]);
        let silent = silent.count() / CYCLE * CYCLE;
        let goes_on = |from: usize| {
            let next = sound.get(from..).unwrap_or_default();
            let next = &next[..next.len().min(100)];
            !next.is_empty() && is_same(&heard[at + silent..], next, volume)
        };
        // Of the cycles that are silent some may have been missed by the recorder, and some by the way out.
        let missed = (0..=silent).rev().step_by(CYCLE);
        let on = missed.map(|it| own + it).find(|it| goes_on(*it));
        let Some(on) = on.filter(|_| (1..=MOST_MISSED * CYCLE).contains(&silent)) else {
            println!("followed to {own}, and then {silent} frames of silence");
            return own;
        };
        own = on;
        println!("the server missed {silent} frames at {own}");
        at += silent;
    }
}

/// How often an end is played. After the last cycle nothing shows whether the server missed it, and it misses few, so one of
/// these may be cut. A player that leaves something out each time, or every other time, cuts two or more.
const TRIES: usize = 4;

/// Whether each time that it was played, but for one, is heard to its very last frame.
fn is_heard_whole(heard: &[[f32; 2]], sound: &[[f32; 2]], volume: f32) -> bool {
    let mut from = 0;
    let whole = (0..TRIES).filter(|_| {
        let Some(at) = find(heard, from, sound, volume) else {
            return false;
        };
        let own = followed(&heard[at..], sound, volume);
        // The next may begin soon after one that was cut.
        from = at + own;
        own == sound.len()
    });
    let whole = whole.count();
    println!("{whole} of {TRIES} heard to the end");
    whole + 1 >= TRIES
}

/// How often the server had no more to play of a stream that it was to play, in its own word. That it has this word still is
/// what [`the_server_s_log_says_that_a_stream_ran_dry`] asserts.
fn dry() -> usize {
    let said = std::fs::read_to_string("/tmp/pulse.log").unwrap();
    said.lines().filter(|it| it.contains("UNDERFLOW")).count()
}

fn frame(place: Duration) -> usize {
    usize::try_from(place.as_micros() * 48 / 1_000).unwrap()
}

/// The server takes 1,024 frames at a time, and what is paused within them is heard to their end or not at all.
const NEAR: usize = 2 * 1_024;

#[test]
fn a_recorder_hears_each_sample_from_the_place_that_the_player_tells() {
    sandboxed(
        "a_recorder_hears_each_sample_from_the_place_that_the_player_tells",
        || {
            let recorder = Recorder::start();
            let (player, events, samples) = play(48_000);
            let sound = samples.as_chunks::<2>().0;
            past(&player, 1_000);
            player.pause();
            thread::sleep(Duration::from_millis(400));
            let paused = player.now().place;
            thread::sleep(Duration::from_millis(400));
            assert_eq!(player.now().place, paused);
            player.play();
            past(&player, 1_700);
            assert_eq!(dry(), 0, "the server had to wait for the player");
            player.seek(Duration::from_secs(3));
            // To seek empties the server, so it may run dry until the first of what follows is there.
            past(&player, 3_300);
            let sought = dry();
            past(&player, 3_500);
            player.volume(0.5);
            past(&player, 4_000);
            player.pause();
            assert_eq!(dry(), sought, "the server had to wait for the player");
            thread::sleep(Duration::from_millis(400));
            let halved = player.now().place;
            for _ in 0..TRIES {
                player.seek(Duration::from_millis(4_600));
                player.play();
                assert_eq!(events.recv_timeout(PATIENCE), Ok(Event::Ended));
                let now = player.now();
                assert_eq!(
                    (now.state, now.place),
                    (State::Ended, Duration::from_secs(5))
                );
            }
            let heard = recorder.stop();

            // From the first sample to the pause, each one, and the place that was told is where it stopped.
            let begin = find(&heard, 0, sound, 1.0).unwrap();
            let first = followed(&heard[begin..], sound, 1.0);
            println!("paused at frame {}, heard {first}", frame(paused));
            assert!(
                first.abs_diff(frame(paused)) <= NEAR,
                "{first} heard, and told {paused:?}"
            );
            // It goes on from there: nothing is lost by the pause, nor heard twice.
            let on = first + NEAR;
            let again = find(&heard, begin + first, &sound[on..], 1.0).unwrap();
            let silence = again - (begin + on);
            assert!(
                (24_000..96_000).contains(&silence),
                "{silence} frames between"
            );
            // The first sample after the seek is the one that was asked for.
            let sought = find(&heard, again, &sound[144_000..], 1.0).unwrap();
            assert!(followed(&heard[sought..], &sound[144_000..], 1.0) > 20_000);
            // At a half, each sample is half, until where the player said that it paused.
            let quiet = find(&heard, sought, &sound[180_000..], 0.5).unwrap();
            let last = 180_000 + followed(&heard[quiet..], &sound[180_000..], 0.5);
            println!("paused at frame {}, heard {last}", frame(halved));
            assert!(
                last.abs_diff(frame(halved)) <= NEAR,
                "{last} heard, and told {halved:?}"
            );
            // And after the last seek, to the very last.
            assert!(is_heard_whole(&heard[quiet..], &sound[220_800..], 0.5));
        },
    );
}

/// The count of [`dry`] says something only while the server words it so. A client that isn't ours leaves it waiting here.
#[test]
fn the_server_s_log_says_that_a_stream_ran_dry() {
    sandboxed("the_server_s_log_says_that_a_stream_ran_dry", || {
        let mut pacat = Command::new("pacat");
        pacat.args(["--playback", "--raw", "--latency-msec=20"]);
        let mut pacat = pacat.stdin(Stdio::piped()).spawn().unwrap();
        let mut sound = pacat.stdin.take().unwrap();
        // A fifth of a second of it, and then nothing, though it hasn't ended.
        sound.write_all(&[1; 44_100 * 4 / 5]).unwrap();
        sound.flush().unwrap();
        let begin = Instant::now();
        while dry() == 0 {
            assert!(
                begin.elapsed() < Duration::from_secs(5),
                "it has no word for it, or another"
            );
            thread::sleep(Duration::from_millis(20));
        }
        drop(sound);
        pacat.kill().unwrap();
        pacat.wait().unwrap();
    });
}

#[test]
fn a_sound_of_fifty_milliseconds_is_heard_whole_and_ends() {
    sandboxed(
        "a_sound_of_fifty_milliseconds_is_heard_whole_and_ends",
        || {
            let recorder = Recorder::start();
            let (player, events, samples) = play_for(48_000, 2_400);
            for again in 1..=TRIES {
                assert_eq!(events.recv_timeout(PATIENCE), Ok(Event::Ended));
                assert_eq!(player.now().place, Duration::from_millis(50));
                if again < TRIES {
                    player.play();
                }
            }
            let sound = samples.as_chunks::<2>().0;
            assert!(is_heard_whole(&recorder.stop(), sound, 1.0));
        },
    );
}

#[test]
fn a_server_that_is_killed_is_gone_and_one_that_is_started_again_plays_on() {
    sandboxed(
        "a_server_that_is_killed_is_gone_and_one_that_is_started_again_plays_on",
        || {
            let (player, events, _) = play(44_100);
            past(&player, 700);
            let killed = Command::new("pkill")
                .args(["-KILL", "pipewire-pulse"])
                .status()
                .unwrap();
            assert!(killed.success());
            assert_eq!(
                events.recv_timeout(PATIENCE),
                Ok(Event::Failed(Fault::ServerGone))
            );
            let place = player.now().place;
            assert!(
                place >= Duration::from_millis(700) && place < Duration::from_secs(4),
                "{place:?}"
            );
            player.play();
            let again = events.recv_timeout(PATIENCE).unwrap();
            assert!(
                matches!(again, Event::Failed(Fault::NoServer | Fault::ServerGone)),
                "{again:?}"
            );
            assert_eq!(player.now().place, place);
            assert!(Command::new("/own/server.sh").status().unwrap().success());
            let begin = Instant::now();
            while player.now().place == place {
                assert!(begin.elapsed() < PATIENCE);
                if player.now().state != State::Playing {
                    player.play();
                }
                thread::sleep(Duration::from_millis(100));
            }
            assert_eq!(
                events
                    .try_iter()
                    .filter(|event| *event == Event::Ended)
                    .count(),
                0
            );
        },
    );
}

#[test]
fn while_the_last_of_it_plays_a_pause_holds_it_and_a_seek_goes_back() {
    sandboxed(
        "while_the_last_of_it_plays_a_pause_holds_it_and_a_seek_goes_back",
        || {
            // Mono would be asked of the file; here another rate than the way out's, which the server converts.
            let (player, events, _) = play(8_000);
            player.seek(Duration::from_millis(4_300));
            // The last 200 ms lie at the server, and it was told that no more comes.
            past(&player, 4_850);
            player.pause();
            thread::sleep(Duration::from_millis(500));
            let now = player.now();
            assert_eq!(now.state, State::Paused);
            assert!(now.place < Duration::from_secs(5));
            player.seek(Duration::from_millis(4_400));
            player.play();
            past(&player, 4_850);
            player.seek(Duration::from_millis(1_000));
            past(&player, 1_300);
            assert!(
                events.try_recv().is_err(),
                "the end of what was left behind isn't this one's"
            );
            for _ in 0..30 {
                player.seek(Duration::from_millis(2_000));
                player.pause();
                thread::sleep(Duration::from_millis(3));
                player.play();
                thread::sleep(Duration::from_millis(7));
            }
            past(&player, 2_200);
            player.seek(Duration::from_secs(9));
            assert_eq!(events.recv_timeout(PATIENCE), Ok(Event::Ended));
            player.play();
            past(&player, 200);
            assert_eq!(player.now().state, State::Playing);
        },
    );
}
