//! Copies for other programs: what is handed out is what was promised, what a person changed stays, and the rest goes in
//! time.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::support::{folder, poll_once};
use native_core::error::Error;
use native_http::copies::{Copies, Copy, Limits};
use native_http::digest::Digest;
use native_http::download::Promise;
use native_http::runtime::Runtime;

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Copies in a folder of the test's own, with room for 250 bytes.
struct Place {
    runtime: Runtime,
    folder: PathBuf,
    copies: Copies,
}

/// A file of a hundred of this letter.
fn of(letter: u8) -> Promise {
    Promise {
        length: 100,
        digest: Digest::of(&[letter; 100]),
    }
}

impl Place {
    fn new(test: &str) -> Self {
        let folder = folder(test).join("copies");
        let limits = Limits {
            room: 250,
            ..Limits::default()
        };
        Self {
            runtime: Runtime::new().unwrap(),
            copies: Copies::new(&folder, limits),
            folder,
        }
    }

    /// Asks for a copy of a hundred of this letter, and says whether it had to be fetched.
    fn give(&self, name: &str, letter: u8) -> (Copy, bool) {
        let mut is_fetched = false;
        let copy = self.copies.give(name, of(letter), async |to: &Path| {
            is_fetched = true;
            fs::write(to, [letter; 100]).map_err(|why| Error::File(why.to_string()))
        });
        (self.runtime.block_on(copy).unwrap(), is_fetched)
    }

    fn clear(&self) {
        self.runtime.block_on(self.copies.clear());
    }

    /// Everything beneath the folder that is no folder, by its name.
    fn names(&self) -> Vec<String> {
        let folders = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let files = folders.flat_map(|it| fs::read_dir(it.path()).into_iter().flatten());
        let names = files
            .flatten()
            .map(|it| it.file_name().to_string_lossy().into_owned());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }
}

/// Has it that a file was last handed out, or written, so long ago.
fn date(path: &Path, ago: Duration) {
    dated(path, SystemTime::now() - ago);
}

fn dated(path: &Path, when: SystemTime) {
    let mut options = File::options();
    #[cfg(not(windows))]
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // `FILE_WRITE_ATTRIBUTES`, which a file only for reading allows, and `FILE_FLAG_BACKUP_SEMANTICS`, by which a folder
        // is opened.
        options.access_mode(0x100).custom_flags(0x0200_0000);
    }
    options.open(path).unwrap().set_modified(when).unwrap();
}

/// Has a program save another content in the place of a copy, as most do: a new file by the old one's name.
fn save_over(path: &Path, bytes: &[u8]) {
    let beside = path.with_extension("tmp");
    fs::write(&beside, bytes).unwrap();
    // Windows lets nothing take the place of a file that is only for reading.
    #[cfg(windows)]
    fs::remove_file(path).unwrap();
    fs::rename(&beside, path).unwrap();
}

#[test]
fn a_copy_is_private_and_only_to_be_read_and_the_same_is_handed_out_again() {
    let place = Place::new("copies-private");
    let (first, is_fetched) = place.give("../harbor plan.docx", b'a');
    assert!(is_fetched && first.changed.is_empty());
    assert_eq!(first.path.file_name().unwrap(), "harbor plan.docx");
    assert!(first.path.starts_with(&place.folder));
    assert_eq!(fs::read(&first.path).unwrap(), [b'a'; 100]);
    assert!(fs::metadata(&first.path).unwrap().permissions().readonly());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let parent = first.path.parent().unwrap();
        let modes = [&first.path, parent, &place.folder].map(mode);
        assert_eq!(modes, [0o400, 0o700, 0o700]);
    }
    assert_eq!(place.give("../harbor plan.docx", b'a'), (first, false));
    // Another file of the same name lies elsewhere, and another name of the same file is its own.
    let (other, is_fetched) = place.give("harbor plan.docx", b'b');
    assert!(is_fetched && other.changed.is_empty());
    let (named, is_fetched) = place.give("harbor.docx", b'a');
    assert!(is_fetched && named.changed.is_empty());
}

#[test]
fn a_changed_copy_is_never_handed_out_and_is_named_beside_a_fresh_one() {
    let place = Place::new("copies-changed");
    let (first, _) = place.give("a.docx", b'a');
    save_over(&first.path, b"more words");
    date(&first.path, HOUR);
    let (second, is_fetched) = place.give("a.docx", b'a');
    assert!(is_fetched);
    assert_eq!(second.path.file_name().unwrap(), "a (1).docx");
    assert_eq!(second.changed, std::slice::from_ref(&first.path));
    // The fresh one is found from then on, and as many bytes that are others are a change too.
    assert_eq!(place.give("a.docx", b'a'), (second.clone(), false));
    save_over(&second.path, &[b'!'; 100]);
    let (third, is_fetched) = place.give("a.docx", b'a');
    assert!(is_fetched);
    assert_eq!(third.path.file_name().unwrap(), "a (2).docx");
    assert_eq!(
        third.changed,
        [second.path, first.path.clone()],
        "the latest first"
    );
    assert_eq!(fs::read(&first.path).unwrap(), b"more words");
}

/// Such as one that a program left without a right to read it.
#[cfg(unix)]
#[test]
fn a_copy_that_can_t_be_read_holds_up_no_fresh_one() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new("copies-unreadable");
    let (first, _) = place.give("a.docx", b'a');
    save_over(&first.path, &[b'!'; 100]);
    fs::set_permissions(&first.path, fs::Permissions::from_mode(0o000)).unwrap();
    let (second, is_fetched) = place.give("a.docx", b'a');
    assert!(is_fetched);
    assert_eq!(second.changed, std::slice::from_ref(&first.path));
    // It isn't known to be nobody's work either.
    fs::set_permissions(&first.path, fs::Permissions::from_mode(0o600)).unwrap();
    date(&first.path, 400 * DAY);
    fs::set_permissions(&first.path, fs::Permissions::from_mode(0o000)).unwrap();
    place.clear();
    assert!(first.path.exists());
}

#[test]
fn what_is_fetched_wrong_or_not_to_its_end_leaves_nothing() {
    let place = Place::new("copies-failed");
    let lied = place.copies.give("a.pdf", of(b'a'), async |to: &Path| {
        fs::write(to, [b'b'; 100]).map_err(|why| Error::File(why.to_string()))
    });
    let lied = place.runtime.block_on(lied);
    assert!(matches!(lied, Err(Error::Corrupt(_))), "{lied:?}");
    let failed = place
        .copies
        .give("a.pdf", of(b'a'), async |_: &Path| Err(Error::Timeout));
    assert_eq!(place.runtime.block_on(failed), Err(Error::Timeout));
    assert_eq!(place.names(), [""; 0]);
    // Let go of as it is on its way: the name it held is free again.
    let (began, begins) = std::sync::mpsc::channel();
    let never = async |to: &Path| {
        began.send(to.to_owned()).unwrap();
        std::future::pending::<Result<(), Error>>().await
    };
    {
        let mut going = Box::pin(place.copies.give("a.pdf", of(b'a'), never));
        let held = loop {
            let once = std::future::poll_fn(|context| {
                std::task::Poll::Ready(going.as_mut().poll(context).is_pending())
            });
            assert!(place.runtime.block_on(once));
            if let Ok(held) = begins.try_recv() {
                break held;
            }
            std::thread::yield_now();
        };
        assert!(held.exists());
        // One that is on its way is no changed copy to another ask, and isn't handed out.
        let (copy, is_fetched) = place.give("a.pdf", b'a');
        assert!(is_fetched && copy.changed.is_empty());
        assert_ne!(copy.path, held);
    }
    assert_eq!(place.names(), ["a (1).pdf"]);
    _ = poll_once(&place.runtime, place.copies.clear());
}

#[test]
fn copies_go_by_age_and_by_room_and_none_that_was_just_handed_out() {
    let place = Place::new("copies-cleared");
    let give = |name: &str, letter, ago| {
        let (copy, _) = place.give(name, letter);
        date(&copy.path, ago);
        copy.path
    };
    // Over the room at once, and all of them young.
    give("a", b'a', 23 * HOUR);
    give("b", b'b', 23 * HOUR);
    give("c", b'c', 23 * HOUR);
    place.clear();
    assert_eq!(place.names(), ["a", "b", "c"]);
    // Of those that may go, the one handed out longest ago does, and no more than has to.
    give("c", b'c', 3 * DAY);
    give("b", b'b', 2 * DAY);
    place.clear();
    assert_eq!(place.names(), ["a", "b"]);
    // With room for it, one goes by its age alone.
    give("b", b'b', 6 * DAY);
    place.clear();
    assert_eq!(place.names(), ["a", "b"]);
    let b = give("b", b'b', 7 * DAY + HOUR);
    // It is young again by being handed out again.
    assert_eq!(place.give("b", b'b').0.path, b);
    place.clear();
    assert_eq!(place.names(), ["a", "b"]);
    give("b", b'b', 7 * DAY + HOUR);
    place.clear();
    assert_eq!(place.names(), ["a"]);
    // A clock that was set back makes none old.
    let a = give("a", b'a', Duration::ZERO);
    dated(&a, SystemTime::now() + 30 * DAY);
    place.clear();
    assert_eq!(place.names(), ["a"]);
}

/// Whatever its age and however full it is, whether its length is the same, and after a crash too.
#[test]
fn a_changed_copy_is_never_cleared() {
    let place = Place::new("copies-kept");
    for (letter, bytes) in [
        (b'a', &b"more words"[..]),
        (b'b', &[b'!'; 100]),
        (b'c', &[b'!'; 900]),
    ] {
        let name = char::from(letter).to_string();
        let (copy, _) = place.give(&name, letter);
        save_over(&copy.path, bytes);
        date(&copy.path, 400 * DAY);
    }
    // One written into the folder under a name of its own is a person's too.
    let (copy, _) = place.give("d", b'd');
    let own = copy.path.with_file_name("my notes");
    fs::write(&own, "words").unwrap();
    date(&own, 400 * DAY);
    date(&copy.path, 400 * DAY);
    place.clear();
    assert_eq!(place.names(), ["a", "b", "c", "my notes"]);
    // They take none of the copies' room, which 900 bytes of theirs would be more than.
    let (young, _) = place.give("e", b'e');
    date(&young.path, 2 * DAY);
    place.clear();
    assert_eq!(place.names(), ["a", "b", "c", "e", "my notes"]);
}

/// One that is no copy any more is read through once, and not at each clearing, for as long as its length and its time are
/// the same.
#[test]
fn a_changed_copy_isn_t_read_through_again_as_the_rest_is_cleared() {
    let place = Place::new("copies-known");
    let (copy, _) = place.give("a", b'a');
    let long_ago = SystemTime::now() - 30 * DAY;
    let save = |bytes: &[u8]| {
        save_over(&copy.path, bytes);
        dated(&copy.path, long_ago);
        place.clear();
        copy.path.exists()
    };
    assert!(save(&[b'!'; 100]));
    // Were it read, it would be the copy again, and too old.
    assert!(save(&[b'a'; 100]));
    dated(&copy.path, long_ago - HOUR);
    place.clear();
    assert!(!copy.path.exists());
}

/// A program saves in the moment in which its copy is cleared: before, between or after, what it saved is there. Windows holds
/// a program off from a file that is being removed, so the order doesn't come about there.
#[cfg(unix)]
#[test]
fn what_is_saved_as_a_copy_is_cleared_stays() {
    let place = Place::new("copies-race");
    for round in 0..1500_u32 {
        let (copy, _) = place.give("a", b'a');
        date(&copy.path, 30 * DAY);
        let beside = copy.path.with_extension("tmp");
        let path = copy.path.clone();
        std::thread::scope(|threads| {
            let saving = threads.spawn(move || {
                fs::write(&beside, b"mine").unwrap();
                for _ in 0..round * 16 {
                    std::hint::spin_loop();
                }
                fs::rename(&beside, &path).unwrap();
            });
            place.clear();
            saving.join().unwrap();
        });
        let folder = copy.path.parent().unwrap();
        let there = fs::read_dir(folder).unwrap().map(|it| it.unwrap().path());
        let there: Vec<_> = there.map(|it| fs::read(it).unwrap()).collect();
        assert!(there.iter().any(|it| it == b"mine"), "{round}: {there:?}");
        fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn what_a_crash_left_goes_after_a_day_and_nothing_else_is_touched() {
    let place = Place::new("copies-crash");
    let (copy, _) = place.give("a", b'a');
    let beside = |name: &str| copy.path.with_file_name(name);
    let left = [beside(".a.1-1-1.part"), beside("held")];
    let fresh = [beside(".b.1-1-1.part"), beside("holds")];
    for (path, bytes) in left.iter().chain(&fresh).zip(["half", "", "half", ""]) {
        fs::write(path, bytes).unwrap();
    }
    left.iter().for_each(|it| date(it, 2 * DAY));
    // A folder of a copy that is gone, and what isn't ours, which nothing here put there.
    let gone = place.folder.join("0".repeat(64));
    let others = place.folder.join("others");
    for folder in [&gone, &others] {
        fs::create_dir(folder).unwrap();
        date(folder, 30 * DAY);
    }
    let own = others.join("a");
    fs::write(&own, [b'a'; 100]).unwrap();
    date(&own, 30 * DAY);
    #[cfg(unix)]
    {
        let link = place.folder.join("1".repeat(64));
        std::os::unix::fs::symlink(&others, link).unwrap();
        std::os::unix::fs::symlink(&own, beside("link")).unwrap();
    }
    place.clear();
    assert!(!gone.exists() && own.exists() && copy.path.exists());
    assert!(left.iter().all(|it| !it.exists()));
    assert!(fresh.iter().all(|it| it.exists()));
    #[cfg(unix)]
    assert!(fs::symlink_metadata(beside("link")).is_ok());
}
