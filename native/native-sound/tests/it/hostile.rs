//! Files that are damaged, that lie, or that were made to do harm.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::{self, File};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use native_sound::{
    Decoder, Envelope, Fault, LONGEST, LONGEST_DRAWN, Piece, Progress, Read, Source,
};

use crate::envelope::over;
use crate::support::{Told, Written, after, file, off, rest, wav, wav_head, written};

#[test]
fn what_is_no_file_or_too_long_is_not_read() {
    let folder = Decoder::at(&file("")).unwrap_err();
    assert_eq!(folder, Fault::Unreadable(std::io::ErrorKind::InvalidInput));
    let missing = Decoder::at(&file("missing")).unwrap_err();
    assert_eq!(missing, Fault::Unreadable(std::io::ErrorKind::NotFound));
    assert_eq!(
        Decoder::at(&written("empty", b"")).unwrap_err(),
        Fault::UnknownKind
    );

    let long = written("long", &wav_head(44_100, 2, 4));
    let sparse = File::options().write(true).open(&*long).unwrap();
    sparse.set_len(LONGEST + 1).unwrap();
    assert_eq!(Decoder::at(&long).unwrap_err(), Fault::TooLong);
    sparse.set_len(LONGEST).unwrap();
    assert!(Decoder::at(&long).is_ok());
}

#[cfg(unix)]
#[test]
fn a_pipe_is_refused_and_not_waited_for() {
    let (reader, _writer) = std::io::pipe().unwrap();
    let pipe = File::from(std::os::fd::OwnedFd::from(reader));
    assert_eq!(
        Decoder::open(pipe).unwrap_err(),
        Fault::Unreadable(std::io::ErrorKind::InvalidInput)
    );
    // By its path, where to open it alone would wait for a writer that never comes.
    let path = std::env::temp_dir().join(format!("pipe-{}", std::process::id()));
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(made.unwrap().success());
    let (tell, told) = std::sync::mpsc::channel();
    let by = path.clone();
    std::thread::spawn(move || tell.send(Decoder::at(&by).unwrap_err()));
    let refused = told.recv_timeout(Duration::from_secs(20));
    fs::remove_file(path).unwrap();
    assert_eq!(
        refused,
        Ok(Fault::Unreadable(std::io::ErrorKind::InvalidInput))
    );
}

#[test]
fn a_file_that_was_cut_plays_as_far_as_it_goes() {
    for name in ["sweep.mp3", "sweep.flac", "sweep.ogg", "sweep.opus"] {
        let whole = fs::read(file(name)).unwrap();
        let mut decoder = Decoder::at(&written(name, &whole[..whole.len() / 2])).unwrap();
        let (pieces, ended) = all(&mut decoder);
        let heard: usize = pieces.iter().map(|piece| piece.samples.len() / 2).sum();
        let heard = decoder.shape().time(u64::try_from(heard).unwrap());
        assert!(
            heard > Duration::from_millis(150) && heard < Duration::from_millis(1_800),
            "{name}: {heard:?}"
        );
        assert_eq!(ended, Ok(()), "{name}");
    }
    // Matroska and MP4 say how long they are, and their readers refuse one that is shorter.
    for name in ["sweep.mka", "sweep.webm", "sweep.mp4"] {
        let whole = fs::read(file(name)).unwrap();
        assert!(
            Decoder::at(&written(name, &whole[..whole.len() / 2])).is_err(),
            "{name}"
        );
    }
}

#[test]
fn noise_in_the_middle_costs_what_it_covers_and_the_rest_keeps_its_place() {
    // An MP3 tells no places, so its own shift by what was lost.
    for (name, rate) in [
        ("sweep.flac", 44_100),
        ("sweep.opus", 48_000),
        ("sweep.ogg", 44_100),
    ] {
        let mut bytes = fs::read(file(name)).unwrap();
        // Past the code books, which are half of the shortest file.
        let from = bytes.len() * 6 / 10;
        bytes[from..from + 300].fill(0xA5);
        let mut decoder =
            Decoder::at(&written(name, &bytes)).unwrap_or_else(|fault| panic!("{name}: {fault}"));
        let (pieces, ended) = all(&mut decoder);
        assert_eq!(ended, Ok(()), "{name}");
        let last = pieces.last().unwrap();
        let end = last.at + u64::try_from(last.samples.len() / 2).unwrap();
        assert!(end >= u64::from(rate) * 2, "{name}: {end}");
        let late: Vec<_> = pieces
            .iter()
            .filter(|piece| piece.at > u64::from(rate) * 7 / 4)
            .collect();
        let samples: Vec<f32> = late
            .iter()
            .flat_map(|piece| piece.samples.clone())
            .collect();
        let (lag, error) = off(&samples[..8_000], late[0].at, rate);
        assert!(
            lag.abs() <= 1 && error < 0.1,
            "{name}: {lag} frames, {error}"
        );
    }
    // In WebM, a block whose length is a wrong number is left out, and the next one plays.
    let mut bytes = fs::read(file("sweep.webm")).unwrap();
    assert_eq!(
        bytes[11_761..11_763],
        [0xA3, 0x40],
        "a block's mark and length"
    );
    bytes[11_764] = 0xFF;
    let (pieces, ended) = all(&mut Decoder::at(&written("block.webm", &bytes)).unwrap());
    assert_eq!((pieces.len(), ended), (100, Ok(())));
    assert!(pieces.last().unwrap().at > 95_000);
    // It has no mark by which a reader finds its way again after more: it plays that far, and says that it is damaged.
    for name in ["sweep.mka", "sweep.webm"] {
        let mut bytes = fs::read(file(name)).unwrap();
        let from = bytes.len() * 6 / 10;
        bytes[from..from + 300].fill(0xA5);
        let (pieces, ended) = all(&mut Decoder::at(&written(name, &bytes)).unwrap());
        let last = pieces.last().unwrap();
        assert!(last.at > 20_000, "{name}: {}", last.at);
        assert_eq!(ended, Err(Fault::Damaged), "{name}");
    }
}

/// Every piece until the end, or the fault.
fn all(decoder: &mut Decoder) -> (Vec<Piece>, Result<(), Fault>) {
    let mut pieces = Vec::new();
    loop {
        match decoder.read() {
            Ok(Read::Piece(piece)) => pieces.push(piece),
            Ok(Read::End { .. }) => return (pieces, Ok(())),
            Ok(Read::Later) => {}
            Err(fault) => return (pieces, Err(fault)),
        }
    }
}

#[test]
fn a_wav_that_lies_about_its_length_ends_where_its_samples_do() {
    let (bytes, samples) = wav(44_100, 44_100);
    for told in [u32::MAX, u32::MAX - 36, 44_100 * 4 * 10] {
        let mut lie = wav_head(44_100, 2, told);
        lie.extend(&bytes[44..]);
        let mut decoder = Decoder::at(&written("lie.wav", &lie)).unwrap();
        let (pieces, end) = rest(&mut decoder).unwrap();
        assert_eq!(end, Some(44_100), "{told}");
        let heard: Vec<f32> = pieces.into_iter().flat_map(|piece| piece.samples).collect();
        assert_eq!(heard, samples, "{told}");
    }
}

#[test]
fn a_rate_or_channels_that_no_sound_has_are_refused() {
    for (rate, channels) in [
        (0, 2),
        (999, 2),
        (384_001, 2),
        (u32::MAX, 2),
        (44_100, 0),
        (44_100, 9),
        (44_100, u16::MAX),
    ] {
        let mut lie = wav_head(rate, channels, 4_000);
        lie.resize(4_044, 1);
        let fault = Decoder::at(&written("rate.wav", &lie)).unwrap_err();
        assert!(
            matches!(fault, Fault::Shape | Fault::Damaged | Fault::UnknownKind),
            "{rate}, {channels}: {fault:?}"
        );
    }
}

#[cfg(target_os = "linux")]
/// A page of Ogg that holds these packets, each shorter than 64 KB.
fn page(flags: u8, sequence: u32, packets: &[&[u8]]) -> Vec<u8> {
    let mut lace = Vec::new();
    for packet in packets {
        lace.extend(std::iter::repeat_n(255, packet.len() / 255));
        lace.push(u8::try_from(packet.len() % 255).unwrap());
    }
    let mut page = b"OggS\0".to_vec();
    page.push(flags);
    page.extend([0; 8]);
    page.extend(1_u32.to_le_bytes());
    page.extend(sequence.to_le_bytes());
    page.extend([0; 4]);
    page.push(u8::try_from(lace.len()).unwrap());
    page.extend(lace);
    for packet in packets {
        page.extend(*packet);
    }
    let sum = page.iter().fold(0_u32, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte) << 24, |sum, _| {
            sum << 1 ^ if sum >> 31 == 1 { 0x04C1_1DB7 } else { 0 }
        })
    });
    page[22..26].copy_from_slice(&sum.to_le_bytes());
    page
}

#[cfg(target_os = "linux")]
/// Bits, the lowest of each byte first, as Vorbis writes them.
#[derive(Default)]
struct Bits(Vec<bool>);

#[cfg(target_os = "linux")]
impl Bits {
    fn put(&mut self, value: u64, count: u32) {
        self.0
            .extend((0..count).map(|bit| value.checked_shr(bit).unwrap_or(0) & 1 == 1));
    }

    fn bytes(&self) -> Vec<u8> {
        let byte = |bits: &[bool]| {
            bits.iter()
                .rev()
                .fold(0, |byte, &bit| byte << 1 | u8::from(bit))
        };
        self.0.chunks(8).map(byte).collect()
    }
}

#[cfg(target_os = "linux")]
/// A Vorbis file of so many code books, each told in 40 bytes and made into 2 to this power of vectors of 64 bytes.
fn heavy(books: u64, power: u32) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.put(books - 1, 8);
    for _ in 0..books {
        bits.put(0x56_4342, 24);
        bits.put(16, 16);
        bits.put(1 << power, 24);
        // In the order of their lengths, each as long as the power, all in one stretch.
        bits.put(1, 1);
        bits.put(u64::from(power) - 1, 5);
        bits.put(1 << power, power + 1);
        bits.put(1, 4);
        bits.put(0, 64);
        bits.put(0, 4);
        bits.put(0, 1);
        // Made from as many numbers as give no more than there are entries, to the 16th power.
        bits.put(0, if power < 16 { 1 } else { 2 });
    }
    // One time of zero, a floor, a residue, a mapping and a mode, as small as they may be.
    bits.put(0, 6);
    bits.put(0, 16);
    bits.put(0, 6);
    bits.put(1, 16);
    bits.put(0, 5);
    bits.put(0, 2);
    bits.put(0, 4);
    bits.put(0, 6);
    bits.put(0, 16);
    bits.put(0, 24 * 3);
    bits.put(0, 6);
    bits.put(0, 8);
    bits.put(0, 4);
    bits.put(0, 6);
    bits.put(0, 16);
    bits.put(0, 1 + 1 + 2 + 8 * 3);
    bits.put(0, 6);
    bits.put(0, 1 + 16 + 16 + 8);
    bits.put(1, 1);
    let setup = [b"\x05vorbis".to_vec(), bits.bytes()].concat();
    let head = b"\x01vorbis\0\0\0\0\x01\x44\xAC\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xB8\x01";
    let notes = b"\x03vorbis\0\0\0\0\0\0\0\0\x01";
    let sound = [0_u8; 40];
    [
        page(2, 0, &[head]),
        page(0, 1, &[notes, &setup]),
        page(4, 2, &[&sound, &sound]),
    ]
    .concat()
}

/// The most memory that this process has had, in megabytes.
#[cfg(target_os = "linux")]
fn heaviest() -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .unwrap();
    line.trim().trim_end_matches(" kB").parse::<u64>().unwrap() / 1024
}

#[cfg(target_os = "linux")]
#[test]
fn a_small_file_that_asks_for_much_memory_is_refused_before_it_gets_any() {
    // One written the same way, whose books are small, is opened: so the other isn't refused for how it is written.
    assert!(Decoder::at(&written("light.ogg", &heavy(40, 10))).is_ok());
    let before = heaviest();
    let refused = Decoder::at(&written("heavy.ogg", &heavy(80, 17))).unwrap_err();
    assert_eq!(refused, Fault::Damaged);
    let after = heaviest();
    assert!(after - before < 64, "{before} MB, then {after} MB");
}

/// An ID3 tag that holds this.
fn tagged(frames: &[u8]) -> Vec<u8> {
    let size = u32::try_from(frames.len()).unwrap();
    let mut tag = b"ID3\x03\0\0".to_vec();
    tag.extend([21, 14, 7, 0].map(|by| u8::try_from(size >> by & 0x7F).unwrap()));
    tag.extend(frames);
    tag
}

#[test]
fn a_tag_before_the_sound_is_left_out_however_large_and_however_deep() {
    let sound = fs::read(file("sweep.mp3")).unwrap();
    let flac = fs::read(file("sweep.flac")).unwrap();
    // A picture of 3 MB, full of what looks like the beginning of a sound.
    let picture = tagged(&[0xFF, 0xFB, 0x90, 0x44].repeat(3 << 18));
    // Chapters in chapters.
    let mut deep = Vec::new();
    for _ in 0..10_000 {
        let mut outer = b"CHAP".to_vec();
        outer.extend(u32::try_from(deep.len() + 17).unwrap().to_be_bytes());
        outer.extend([0; 2 + 17]);
        outer.extend(&deep);
        deep = outer;
    }
    let deep = tagged(&deep);
    let plain = heard(&sound);
    assert_eq!(heard(&[picture.clone(), sound.clone()].concat()), plain);
    assert_eq!(
        heard(&[deep.clone(), picture, sound.clone()].concat()),
        plain
    );
    assert_eq!(
        heard(&[tagged(&[0; 99]), flac.clone()].concat()),
        heard(&flac)
    );
    // Where no tag may be, it is no tag.
    let _ = Decoder::at(&written("junk.mp3", &[b"?".to_vec(), deep, sound].concat()));
    // A tag that is longer than the file, and nothing but tags.
    for bytes in [tagged(&[0; 200])[..100].to_vec(), tagged(b"").repeat(100)] {
        assert_eq!(
            Decoder::at(&written("tags", &bytes)).unwrap_err(),
            Fault::UnknownKind
        );
    }
}

/// All that comes of it, and the length that it says.
fn heard(bytes: &[u8]) -> (Option<Duration>, Vec<Piece>) {
    let mut decoder = Decoder::at(&written("tagged", bytes)).unwrap();
    let (pieces, ended) = all(&mut decoder);
    assert_eq!(ended, Ok(()));
    (decoder.length(), pieces)
}

#[test]
fn boxes_in_boxes_ten_thousand_deep_are_refused() {
    let whole = fs::read(file("sweep.mp4")).unwrap();
    for kind in [b"moov", b"trak", b"udta", b"meta", b"wave"] {
        let mut deep = Vec::new();
        for _ in 0..10_000 {
            let mut outer = u32::try_from(deep.len() + 8)
                .unwrap()
                .to_be_bytes()
                .to_vec();
            outer.extend(kind);
            outer.extend(&deep);
            deep = outer;
        }
        // Within the movie, and in its place.
        let mut within = u32::try_from(deep.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        within.extend(b"moov");
        within.extend(&deep);
        for boxes in [deep, within] {
            let file = [whole[..28].to_vec(), boxes].concat();
            assert!(Decoder::at(&written("deep.mp4", &file)).is_err());
        }
    }
    // Matroska: a segment, its tags, and simple tags in simple tags; and chapters likewise.
    let element = |id: &[u8], body: &[u8]| {
        let size = u32::try_from(body.len()).unwrap() | 0x1000_0000;
        [id.to_vec(), size.to_be_bytes().to_vec(), body.to_vec()].concat()
    };
    let head = &fs::read(file("sweep.mka")).unwrap()[..40];
    let around: [(&[u8], &[&[u8]]); 2] = [
        (&[0x67, 0xC8], &[&[0x73, 0x73], &[0x12, 0x54, 0xC3, 0x67]]),
        (&[0xB6], &[&[0x45, 0xB9], &[0x10, 0x43, 0xA7, 0x70]]),
    ];
    for (inner, outer) in around {
        let mut deep = Vec::new();
        for _ in 0..10_000 {
            deep = element(inner, &deep);
        }
        for id in outer {
            deep = element(id, &deep);
        }
        let segment = element(&[0x18, 0x53, 0x80, 0x67], &deep);
        let file = [head.to_vec(), segment].concat();
        assert!(Decoder::at(&written("deep.mka", &file)).is_err());
    }
}

/// An atom of MP4 of this kind that holds these.
fn atom(kind: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let size = u32::try_from(body.len() + 8).unwrap().to_be_bytes();
    [&size[..], kind, &body].concat()
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|it| it.to_be_bytes()).collect()
}

/// The sweep, whose movie says that fragments follow, and then this many of them that hold nothing but their names and what
/// is put `beside` what they say of their track.
fn fragmented(count: usize, beside: &[u8]) -> Vec<u8> {
    let mut bytes = fs::read(file("sweep.mp4")).unwrap();
    let at = bytes.windows(4).position(|it| it == b"moov").unwrap() - 4;
    let size = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
    let each = atom(b"trex", &[&words(&[0, 1, 1, 1, 1, 0])]);
    let says = atom(b"mvex", &[&each]);
    let end = at + size as usize;
    bytes.splice(end..end, says.iter().copied());
    let size = size + u32::try_from(says.len()).unwrap();
    bytes[at..at + 4].copy_from_slice(&size.to_be_bytes());
    let track = atom(b"traf", &[&atom(b"tfhd", &[&words(&[0x2_0000, 1])])]);
    let head = atom(
        b"moof",
        &[&atom(b"mfhd", &[&words(&[0, 1])]), &track, beside],
    );
    let fragment = [head, atom(b"mdat", &[])].concat();
    bytes.extend(fragment.repeat(count));
    bytes
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_of_nothing_but_fragments_ends_before_it_takes_much_memory() {
    // Each is kept while the file is open, at seven times its size.
    let few = written("few.mp4", &fragmented(1_000, &[]));
    let mut decoder = Decoder::at(&few).unwrap();
    let far = Duration::from_secs(3_000);
    decoder.seek(1, far).unwrap();
    assert_eq!(all(&mut decoder).1, Ok(()));
    let many = fragmented(4_000_000, &[]);
    // And few, each of which says much.
    let track = atom(b"traf", &[&atom(b"tfhd", &[&words(&[0x2_0000, 1])])]);
    let large = fragmented(20, &track.repeat(300_000));
    for (name, bytes) in [("many.mp4", many), ("large.mp4", large)] {
        ends_before_it_takes_much(&written(name, &bytes), far);
    }
}

#[cfg(target_os = "linux")]
fn ends_before_it_takes_much(many: &std::path::Path, far: Duration) {
    // What the test itself took to write it isn't counted.
    fs::write("/proc/self/clear_refs", "5").unwrap();
    let before = heaviest();
    let mut decoder = Decoder::at(many).unwrap();
    let sought = decoder.seek(1, far).and_then(|()| all(&mut decoder).1);
    let took = heaviest() - before;
    assert_eq!(sought, Err(Fault::Damaged));
    assert!(took < 500, "{took} MB");
}

/// The sweep some times over, each time in a fragment of its own, whose head has as many bytes `beside` its
/// facts. The last of the sound is followed by `chance`.
fn in_fragments(times: usize, beside: usize, chance: &[u8]) -> Vec<u8> {
    let whole = fs::read(file("sweep.mp4")).unwrap();
    let sizes = whole.windows(4).position(|it| it == b"stsz").unwrap() + 12;
    let count = u32::from_be_bytes(whole[sizes..sizes + 4].try_into().unwrap());
    let sizes = &whole[sizes + 4..][..count as usize * 4];
    let sound = &whole[44..36 + 75_086];
    let mut bytes = fragmented(0, &[]);
    let beside = atom(b"free", &[&vec![0; beside]]);
    for number in 0..times {
        // Each packet has 1,024 frames, from its own fragment on.
        let facts = atom(b"tfhd", &[&words(&[0x2_0008, 1, 1_024])]);
        let head = |offset: usize| {
            let offset = u32::try_from(offset).unwrap();
            let run = atom(b"trun", &[&words(&[0x201, count, offset]), sizes]);
            let numbered = atom(b"mfhd", &[&words(&[0, u32::try_from(number).unwrap()])]);
            atom(
                b"moof",
                &[&numbered, &atom(b"traf", &[&facts, &run, &beside])],
            )
        };
        bytes.extend(head(head(0).len() + 8));
        bytes.extend(atom(b"mdat", &[sound, chance]));
    }
    bytes
}

#[test]
fn a_file_in_fragments_plays_on_however_often_a_person_goes_elsewhere_in_it() {
    // Their heads take 30 MB, which is half of what they may: so none may count twice.
    let times = 30;
    let path = written("fragments.mp4", &in_fragments(times, 1 << 20, &[]));
    let mut decoder = Decoder::at(&path).unwrap();
    let each = 87 * 1_024;
    let from = 86 * 1_024 + 136;
    for turn in 0..60_u32 {
        // To the end of one, where the next one's head is read too, forth and back.
        let part = u64::from(turn) * 17 % 28;
        let to = Duration::from_secs_f64(
            f64::from(u32::try_from(from + part * each + 40_000).unwrap()) / 44_100.0,
        );
        let (at, samples) = after(&mut decoder, turn + 1, to, 60_000);
        assert!(samples.len() >= 120_000, "{turn}: it ends at {at}");
        // It is the sweep's own sound of that place.
        let within = i64::try_from((at - from) % each).unwrap();
        let (lag, error) = off(&samples[..8_000], u64::try_from(within).unwrap(), 44_100);
        assert!(lag == 0 && error < 0.01, "{turn}: {lag}, {error}");
    }
}

#[test]
fn a_sound_that_has_a_fragments_name_in_it_by_chance_plays_on() {
    // Each says that 40 MB of a fragment's head follow, as the bytes before the name may, and begins with what may be a box.
    let chance = [&words(&[40 << 20])[..], b"moof", &words(&[16]), b"mfhd"].concat();
    let played = |chance| {
        let mut bytes = in_fragments(8, 0, chance);
        bytes.extend(atom(b"free", &[&vec![0; 41 << 20]]));
        let mut decoder = Decoder::at(&written("chance.mp4", &bytes)).unwrap();
        let (pieces, end) = all(&mut decoder);
        assert_eq!(end, Ok(()));
        pieces
    };
    let sound = played(&chance);
    assert_eq!(sound.len(), 8 * 87);
    assert!(sound == played(&[]), "it is the same sound");
}

/// Changes some bytes of each file, so many times, and opens, plays and seeks what comes of it. Gives how many still
/// opened, and how often a decoder panicked, which nobody outside may see.
fn change(times: u32) -> (usize, usize) {
    let panics = counted();
    let mut opened = 0;
    let mut seed = 1_u64;
    let mut below = |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        usize::try_from(seed >> 33).unwrap() % most
    };
    let names = [
        "sweep.mp3",
        "sweep.flac",
        "sweep.ogg",
        "sweep.opus",
        "sweep.mka",
        "sweep.webm",
        "sweep.mp4",
        "film.webm",
    ];
    for name in names {
        let whole = fs::read(file(name)).unwrap();
        for time in 0..times {
            let mut bytes = whole.clone();
            // What a file says of itself is near its beginning, some of it behind longer tables.
            let most = [512, 1_024, bytes.len()][time as usize % 3].min(bytes.len());
            for _ in 0..=below(6) {
                let at = below(most);
                bytes[at] = [0, 255, 127, 128, 1, u8::try_from(below(256)).unwrap()][below(6)];
            }
            if let Ok(mut decoder) = Decoder::at(&written(name, &bytes)) {
                opened += 1;
                let _ = rest(&mut decoder);
                let _ = decoder.seek(1, Duration::from_secs(1));
                let _ = rest(&mut decoder);
            }
        }
    }
    (opened, panics.load(Ordering::Relaxed))
}

/// Counts the panics of this process, and says nothing of them. nextest gives each test a process of its own.
fn counted() -> &'static AtomicUsize {
    static PANICS: AtomicUsize = AtomicUsize::new(0);
    std::panic::set_hook(Box::new(|_| {
        PANICS.fetch_add(1, Ordering::Relaxed);
    }));
    &PANICS
}

/// A file on which the decoder of FLAC panics, by a sum that overflows.
pub fn that_panics() -> Written {
    let mut bytes = fs::read(file("sweep.mp4")).unwrap();
    bytes[945..949].fill(255);
    written("panics.mp4", &bytes)
}

#[test]
fn a_decoder_that_panics_is_a_damaged_file_and_nothing_more() {
    let panics = counted();
    let mut decoder = Decoder::at(&that_panics()).unwrap();
    let (_, ended) = all(&mut decoder);
    assert_eq!(ended, Err(Fault::Damaged));
    assert_eq!(
        panics.load(Ordering::Relaxed),
        1,
        "it didn't panic, so this shows nothing"
    );
    // What panicked isn't used again.
    assert_eq!(decoder.seek(1, Duration::ZERO), Err(Fault::Damaged));
    assert_eq!(decoder.read(), Err(Fault::Damaged));
    assert_eq!(panics.load(Ordering::Relaxed), 1);
}

/// The envelope reads the file by a second decoder, which is held to what the first is.
#[test]
fn an_envelope_of_a_damaged_file_ends_where_the_file_can_be_read_no_more() {
    let panics = counted();
    let file = that_panics();
    let path = file.to_path_buf();
    let envelope = Envelope::read(move || Decoder::at(&path));
    assert_eq!(over(&envelope).progress, Progress::Stopped(Fault::Damaged));
    assert_eq!(panics.load(Ordering::Relaxed), 1, "it didn't panic");

    // Damaged past its middle: what came before that stays.
    let mut bytes = fs::read(crate::support::file("sweep.webm")).unwrap();
    let from = bytes.len() * 6 / 10;
    bytes[from..from + 300].fill(0xA5);
    let file = written("envelope.webm", &bytes);
    let path = file.to_path_buf();
    let envelope = Envelope::read(move || Decoder::at(&path));
    let known = over(&envelope);
    assert_eq!(known.progress, Progress::Stopped(Fault::Damaged));
    assert!(known.until > Duration::from_millis(400), "{known:?}");
    let told = envelope.loudest(Duration::ZERO, known.until, 1)[0].unwrap();
    assert!((0.35..0.45).contains(&told), "{told}");

    // A file that doesn't open, and panics that nobody caught before.
    let envelope = Envelope::read(|| Decoder::at(&crate::support::file("missing")));
    let missing = Fault::Unreadable(std::io::ErrorKind::NotFound);
    assert_eq!(over(&envelope).progress, Progress::Stopped(missing));
    let envelope = Envelope::read(|| Ok(Told::new(|_| panic!("a source's"))));
    assert_eq!(over(&envelope).progress, Progress::Stopped(Fault::Broken));
    let envelope = Envelope::read(|| -> Result<Decoder, Fault> { panic!("an opening's") });
    assert_eq!(over(&envelope).progress, Progress::Stopped(Fault::Broken));
}

#[test]
fn an_envelope_of_a_sound_without_end_ends_after_twelve_hours_of_it() {
    // A minute at a time, of 1,000 frames a second.
    let minutes = |length, place: fn(u64) -> u64| {
        let mut turn = 0;
        let mut source = Told::new(move |number| {
            turn += 1;
            Ok(Read::Piece(Piece {
                number,
                at: place(turn - 1),
                samples: vec![0.5; 60_000],
            }))
        });
        source.length = length;
        source
    };
    let too_long = Progress::Stopped(Fault::TooLong);
    let all = u32::try_from(LONGEST_DRAWN.as_secs() / 60).unwrap();

    let source = minutes(None, |turn| turn * 60_000);
    let asks = source.asks.clone();
    let envelope = Envelope::read(move || Ok(source));
    let known = over(&envelope);
    assert_eq!((known.until, known.progress), (LONGEST_DRAWN, too_long));
    // The one that is too much, and one that was read ahead.
    assert!(asks.load(Ordering::Relaxed) <= all + 2);

    // Each piece says that it is the first.
    let source = minutes(None, |_| 0);
    let asks = source.asks.clone();
    let envelope = Envelope::read(move || Ok(source));
    let known = over(&envelope);
    assert_eq!(
        (known.until, known.progress),
        (Duration::from_secs(60), too_long)
    );
    assert!(asks.load(Ordering::Relaxed) <= all + 2);

    // One that says so of itself isn't begun, and a place beyond all takes no memory.
    let source = minutes(Some(LONGEST_DRAWN + Duration::from_secs(1)), |_| 0);
    let asks = source.asks.clone();
    let envelope = Envelope::read(move || Ok(source));
    let known = over(&envelope);
    assert_eq!((known.until, known.progress), (Duration::ZERO, too_long));
    assert_eq!(asks.load(Ordering::Relaxed), 0);
    let envelope = Envelope::read(move || Ok(minutes(None, |_| u64::MAX - 1)));
    let known = over(&envelope);
    assert_eq!((known.until, known.progress), (Duration::ZERO, too_long));
}

#[test]
fn files_with_changed_bytes_end_nothing() {
    let (opened, _) = change(40);
    assert!(opened > 80, "{opened} opened, so little was decoded");
}

mod stress {
    /// In release, where a sum that overflows panics as it does in a test's build.
    #[test]
    fn thousands_of_changed_files_end_nothing() {
        let (opened, panics) = super::change(1_500);
        println!("12,000 changed files: {opened} opened, {panics} panics, all caught");
        assert!(opened > 3_000, "{opened} opened, so little was decoded");
    }
}
