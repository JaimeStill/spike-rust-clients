//! Content that was fetched once is found again only while it is still what it was, and while there is room for it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs::{self, File};
use std::future::poll_fn;
use std::io::Read;
use std::path::PathBuf;
use std::pin::{Pin, pin};
use std::task::Poll;
use std::time::{Duration, SystemTime};

use crate::support::{Service, folder};
use native_core::error::Error;
use native_fixture::server::reply;
use native_http::cache::Cache;
use native_http::digest::Digest;
use native_http::download::Promise;

const HOUR: Duration = Duration::from_secs(60 * 60);

/// A cache, and a service that has a file of any letter and length.
struct Shelf {
    folder: PathBuf,
    service: Service,
    cache: Cache,
}

fn promise(letter: char, length: usize) -> Promise {
    Promise {
        length: length as u64,
        digest: Digest::of(&vec![letter as u8; length]),
    }
}

impl Shelf {
    fn new(test: &str, room: u64) -> Self {
        Self::at(folder(test).join("held"), room)
    }

    /// Another client of the same folder is one that is made at it.
    fn at(folder: PathBuf, room: u64) -> Self {
        let service = Service::handled(|request, stream| {
            let mut asked = request.line.rsplit('/');
            let length: usize = asked.next().unwrap().parse().unwrap();
            let letter = asked.next().unwrap().as_bytes()[0];
            let held = length.to_string();
            reply(
                stream,
                200,
                &[("Content-Length", &held)],
                &vec![letter; length],
            );
        });
        Self {
            cache: Cache::new(&folder, room),
            folder,
            service,
        }
    }

    fn put_as(&self, letter: char, length: usize, promise: Promise) -> Result<PathBuf, Error> {
        let client = self.service.client();
        self.service.wait(async {
            let segments = [&*letter.to_string(), &*length.to_string()];
            let download = client.download(&segments).await?;
            self.cache.put(download, promise, |_| {}).await
        })
    }

    fn put(&self, letter: char, length: usize) -> PathBuf {
        let promise = promise(letter, length);
        self.put_as(letter, length, promise).unwrap()
    }

    fn find(&self, letter: char, length: usize) -> Option<PathBuf> {
        let promise = promise(letter, length);
        self.service.wait(self.cache.find(&promise)).unwrap()
    }

    /// The letters of what is there, in their order, without a use of any.
    fn held(&self) -> String {
        let files = fs::read_dir(&self.folder).unwrap();
        let mut held: Vec<_> = files
            .map(|it| fs::read(it.unwrap().path()).unwrap()[0])
            .collect();
        held.sort_unstable();
        String::from_utf8(held).unwrap()
    }
}

fn date(path: &PathBuf, at: SystemTime) {
    let file = File::options().write(true).open(path).unwrap();
    file.set_modified(at).unwrap();
}

fn ago(hours: u32) -> SystemTime {
    SystemTime::now() - HOUR * hours
}

#[test]
fn what_was_fetched_is_found_until_it_is_damaged() {
    let shelf = Shelf::new("cache", 1000);
    assert_eq!(shelf.find('a', 100), None);
    let a = shelf.put('a', 100);
    assert_eq!(shelf.find('a', 100), Some(a.clone()));
    let lied = shelf.put_as('b', 100, promise('c', 100));
    assert!(matches!(lied, Err(Error::Corrupt(_))), "{lied:?}");
    assert_eq!(shelf.find('c', 100), None);
    fs::write(&a, [b'!'; 100]).unwrap();
    assert_eq!(shelf.find('a', 100), None);
}

#[test]
fn what_a_crash_left_half_written_goes_after_a_day_and_what_is_being_written_stays() {
    let shelf = Shelf::new("cache-left", 1000);
    let first = shelf.put('a', 100);
    let left = shelf.folder.join(".x.1-1.part");
    let fresh = shelf.folder.join(".y.1-1.part");
    // A large one, which has no part in the room either.
    fs::write(&fresh, [0; 2000]).unwrap();
    fs::write(&left, "half").unwrap();
    date(&left, ago(48));
    shelf.put('b', 100);
    assert!(!left.exists() && fresh.exists() && first.exists());
}

#[test]
fn what_was_used_longest_ago_makes_room_and_to_be_found_is_a_use() {
    let shelf = Shelf::new("cache-order", 300);
    let files: Vec<_> = ('a'..='j').map(|letter| (letter, 30)).collect();
    for (hours, (letter, length)) in (1..).zip(files.iter().rev()) {
        date(&shelf.put(*letter, *length), ago(hours));
    }
    assert_eq!(shelf.held(), "abcdefghij");
    // The oldest is used again. One more byte than there is room for then takes the next, and no more than that.
    assert!(shelf.find('a', 30).is_some());
    shelf.put('k', 1);
    assert_eq!(shelf.held(), "acdefghijk");
    shelf.put('l', 30);
    assert_eq!(shelf.held(), "adefghijkl");
}

#[test]
fn what_was_used_before_the_clock_was_set_back_goes_first() {
    let shelf = Shelf::new("cache-clock", 80);
    let files: Vec<_> = ('a'..='i').map(|letter| (letter, 10)).collect();
    for (letter, length) in &files[..8] {
        date(&shelf.put(*letter, *length), ago(1));
    }
    let ahead = |file: usize, hours| {
        let path = shelf.put(files[file].0, files[file].1);
        date(&path, SystemTime::now() + HOUR * hours);
    };
    ahead(3, 48);
    ahead(4, 24);
    shelf.put('i', 10);
    assert_eq!(shelf.held(), "abcdfghi");
    shelf.put('j', 10);
    assert_eq!(shelf.held(), "abcfghij");
    // One that is found has the time of now again.
    ahead(5, 48);
    assert!(shelf.find('f', 10).is_some());
    shelf.put('k', 10);
    assert!(shelf.held().contains('f'));
}

#[test]
fn of_the_large_ones_the_newest_stays_and_takes_nothing_from_the_rest() {
    let shelf = Shelf::new("cache-large", 800);
    let small: Vec<_> = ('a'..='h').map(|letter| (letter, 100)).collect();
    for (letter, length) in &small {
        shelf.put(*letter, *length);
    }
    // One byte over the eighth, and more than all the room.
    date(&shelf.put('x', 101), ago(1));
    assert_eq!(shelf.held(), "abcdefghx");
    let y = shelf.put('y', 5000);
    assert_eq!(shelf.held(), "abcdefghy");
    // What comes is what stays, even where another was used as its last bytes came.
    let client = shelf.service.client();
    let put = shelf.service.wait(async {
        let download = client.download(&["z", "101"]).await?;
        let used = |_| date(&y, SystemTime::now());
        shelf.cache.put(download, promise('z', 101), used).await
    });
    assert!(put.unwrap().exists());
    assert_eq!(shelf.held(), "abcdefghz");
    // A small one that comes leaves it.
    shelf.put('i', 1);
    assert_eq!(shelf.held(), "bcdefghiz");
}

#[test]
fn in_no_room_at_all_the_last_one_stays() {
    let shelf = Shelf::new("cache-none", 0);
    shelf.put('a', 10);
    shelf.put('b', 10);
    assert_eq!(shelf.held(), "b");
    assert!(shelf.find('b', 10).is_some());
}

/// Has `first` go on until it was woken so many times, and gives what came of it, if it ended.
async fn go_on<T>(first: &mut Pin<&mut impl Future<Output = T>>, wakes: usize) -> Option<T> {
    let mut left = wakes;
    poll_fn(|context| match first.as_mut().poll(context) {
        Poll::Ready(came) => Poll::Ready(Some(came)),
        Poll::Pending if left == 0 => Poll::Ready(None),
        Poll::Pending => {
            left -= 1;
            Poll::Pending
        }
    })
    .await
}

/// Two windows on one item, or one that shows it and has a copy opened: the use that the one notes is none of the other's
/// business, wherever in its reading it is.
#[test]
fn one_that_is_found_twice_at_once_is_found_by_both() {
    const LONG: usize = 20 << 20;
    let shelf = Shelf::new("cache-both", 800);
    let path = shelf.put('x', LONG);
    let promise = promise('x', LONG);
    for damage in [false, true] {
        for wakes in 0.. {
            date(&path, ago(1));
            let ended = shelf.service.wait(async {
                let mut first = pin!(shelf.cache.find(&promise));
                let ended = go_on(&mut first, wakes).await;
                if damage {
                    File::create(&path).unwrap();
                } else {
                    let second = shelf.cache.find(&promise).await;
                    assert_eq!(second, Ok(Some(path.clone())), "{wakes}");
                }
                if ended.is_none() {
                    let first = first.await.unwrap();
                    // What became empty as it was read isn't found, or was read by then.
                    assert!(damage || first.is_some(), "{wakes}");
                }
                ended.is_some()
            });
            if damage {
                fs::write(&path, vec![b'x'; LONG]).unwrap();
            }
            if ended {
                assert!(wakes > 1, "the two never overlapped");
                break;
            }
        }
    }
}

/// A share's server stamps by its own clock.
#[test]
fn one_whose_time_is_a_moment_ahead_is_the_newest_and_not_the_first_to_go() {
    let shelf = Shelf::new("cache-ahead", 80);
    for letter in 'a'..='h' {
        date(&shelf.put(letter, 10), ago(1));
    }
    let ahead = SystemTime::now() + Duration::from_secs(20);
    date(&shelf.put('a', 10), ahead);
    shelf.put('i', 10);
    assert!(shelf.held().contains('a'), "{}", shelf.held());
}

/// As a recording that plays while another window fetches one: the two have one folder.
#[test]
fn a_large_one_that_is_read_is_read_to_its_end_as_another_takes_its_place() {
    let shelf = Shelf::new("cache-read", 800);
    let other = Shelf::at(shelf.folder.clone(), 800);
    let mut read = File::open(shelf.put('x', 200_000)).unwrap();
    let mut begin = [0; 1000];
    read.read_exact(&mut begin).unwrap();
    other.put('y', 300_000);
    assert_eq!(shelf.find('x', 200_000), None);
    let mut rest = Vec::new();
    read.read_to_end(&mut rest).unwrap();
    assert!(rest.len() == 199_000 && rest.iter().all(|it| *it == b'x'));
    // It comes again, and is whole.
    drop(read);
    shelf.put('x', 200_000);
    assert!(shelf.find('x', 200_000).is_some());
}

/// Two windows that put and look at once: what is handed out was there and whole, and no more stays than may.
#[test]
fn two_clients_at_one_cache_end_with_no_more_than_there_is_room_for() {
    let shelf = Shelf::new("cache-two", 800);
    std::thread::scope(|scope| {
        for own in ["abcdefghijkl", "lkjihgfedcba"] {
            let folder = shelf.folder.clone();
            scope.spawn(move || {
                let shelf = Shelf::at(folder, 800);
                for letter in own.chars().cycle().take(60) {
                    let length = if letter < 'd' { 5000 } else { 90 };
                    if shelf.find(letter, length).is_none() {
                        shelf.put(letter, length);
                    }
                }
            });
        }
    });
    shelf.put('z', 90);
    let lengths = fs::read_dir(&shelf.folder).unwrap();
    let mut lengths: Vec<_> = lengths
        .map(|it| it.unwrap().metadata().unwrap().len())
        .collect();
    lengths.sort_unstable();
    assert_eq!(lengths.pop(), Some(5000));
    assert!(lengths.iter().sum::<u64>() <= 800, "{lengths:?}");
}
