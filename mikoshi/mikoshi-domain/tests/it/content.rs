//! Content is shown as what it is, whatever it says of itself, and saved only whole.

use crate::support;

use std::fs;
use std::sync::Mutex;

use crate::support::uploads::folder;
use mikoshi_domain::content::json::Unlaid;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::{Pdfs, Program};
#[cfg(target_os = "linux")]
use mikoshi_domain::content::recording::Helps;
use mikoshi_domain::content::recording::Recordings;
use mikoshi_domain::content::recording::video::Helper;
use mikoshi_domain::content::{
    Asked, BEGINNING, FETCHED_BY_ITSELF, MEMORY_LIMIT, PICTURE_LIMIT, Part, Preview, Text,
    WHOLE_AT_MOST, WHOLE_BY_ITSELF,
};
#[cfg(target_os = "linux")]
use mikoshi_domain::error::Error;
use mikoshi_domain::items::{Item, Items};
use mikoshi_fixture::server::reply;
use mikoshi_fixture::speaker::{Fault, Quiet};
use mikoshi_fixture::store::Store;
use native_core::error::Error as ServiceError;
use native_http::cache::Cache;

struct Shelf {
    store: Store,
    service: support::Service,
    cache: Cache,
}

fn shelf(test: &str) -> Shelf {
    let store = Store::new(1, |it| it);
    let service = store.serve(|_, _| false);
    let cache = Cache::new(folder(test).join("cache"), 1 << 20);
    Shelf {
        store,
        service,
        cache,
    }
}

impl Shelf {
    fn item(&self, media_type: &str, bytes: &[u8]) -> Item {
        let held = self.store.add("a", media_type, bytes, &[]);
        serde_json::from_str(&held.json()).unwrap_or_else(|error| panic!("{error}"))
    }

    fn show(&self, item: &Item) -> Result<Preview, mikoshi_domain::error::Error> {
        self.show_for(item, Asked::ByNobody)
    }

    fn show_for(&self, item: &Item, asked: Asked) -> Result<Preview, mikoshi_domain::error::Error> {
        let items = Items::new(self.service.client());
        self.service
            .wait(items.preview(item, Some(&self.cache), asked, |_| {}))
    }

    /// The text that shows of these bytes.
    fn text(&self, media_type: &str, bytes: &[u8], asked: Asked) -> Text {
        match self.show_for(&self.item(media_type, bytes), asked) {
            Ok(Preview::Text(text)) => text,
            other => panic!("{other:?}"),
        }
    }
}

fn text(kind: Kind, text: &str) -> Preview {
    let text = Text::read(kind, text.to_owned(), Part::Whole, None, || true);
    Preview::Text(text.unwrap_or_else(|it| panic!("{it}")))
}

#[test]
fn each_type_is_shown_as_what_it_is() {
    let shelf = shelf("content-types");
    let show = |media_type, bytes| shelf.show(&shelf.item(media_type, bytes)).unwrap();
    assert_eq!(show("text/plain", b""), Preview::Empty);
    assert_eq!(
        show("text/x-log", b"a\xFFb"),
        text(Kind::Text, "a\u{FFFD}b")
    );
    assert_eq!(show("text/markdown", b"# a"), text(Kind::Markdown, "# a"));
    let json = text(Kind::Json, "{\n  \"a\": 1.0\n}");
    assert_eq!(show("application/json", br#"{"a":1.0}"#), json);
    let Preview::Text(broken) = show("application/json", b"{") else {
        panic!("it isn't text");
    };
    assert_eq!((broken.kind, broken.letters()), (Kind::Text, "{"));
    assert!(matches!(broken.note, Some(Unlaid::Invalid(_))));
    assert_eq!(
        show("application/x-odd", b"words"),
        text(Kind::Text, "words")
    );
    assert_eq!(show("application/x-odd", b"\0\x01"), Preview::Unshown(None));
}

#[test]
fn what_is_not_shown_yet_is_not_fetched_whatever_its_size_and_is_saved_all_the_same() {
    let shelf = shelf("content-media");
    let items = Items::new(shelf.service.client());
    for (media_type, kind) in [
        ("application/pdf", Kind::Pdf),
        ("audio/flac", Kind::Audio),
        ("video/mp4", Kind::Video),
    ] {
        for bytes in [&[7; 7][..], &[7; 101]] {
            let item = shelf.item(media_type, bytes);
            assert_eq!(shelf.show(&item), Ok(Preview::NotYet(kind)));
            // Asked for whatever its length, with a folder or without, it is the same.
            let asked = items.preview(&item, None, Asked::ByPerson, |_| {});
            assert_eq!(shelf.service.wait(asked), Ok(Preview::NotYet(kind)));
            let is_asked = !shelf.service.arrived().is_empty();
            assert!(!is_asked, "{media_type} is fetched");
            let to = folder("content-media-saved").join("a");
            let saved = items.save(&item, &to, None, |_| {});
            assert_eq!(shelf.service.wait(saved), Ok(()));
            assert_eq!(fs::read(&to).unwrap(), bytes);
            assert_eq!(shelf.service.arrived().len(), 1);
        }
        assert_eq!(shelf.show(&shelf.item(media_type, b"")), Ok(Preview::Empty));
    }
}

/// What its kind says is no text is told at once, however long it is, and wherever there is no folder.
#[test]
fn what_is_known_to_be_no_text_is_not_read_to_find_that_out() {
    let shelf = shelf("content-closed");
    let items = Items::new(shelf.service.client());
    for media_type in ["application/zip", "application/msword"] {
        let item = shelf.item(media_type, b"words");
        for asked in [Asked::ByNobody, Asked::ByPerson] {
            let shown = items.preview(&item, None, asked, |_| {});
            assert_eq!(shelf.service.wait(shown), Ok(Preview::Unshown(None)));
        }
        assert!(shelf.service.arrived().is_empty(), "{media_type} is read");
    }
}

/// Without a program that draws, which this one isn't: what is decided before one is asked, and what comes of one that can't be
/// started. `mikoshi-app` has the test of the app's own.
#[test]
fn a_pdf_is_fetched_by_its_size_and_one_that_cant_be_opened_now_can_be_asked_for_again() {
    let shelf = shelf("content-pdf");
    let nowhere = Program::at("/nowhere/at/all");
    let items = Items::new(shelf.service.client()).drawing(Some(Pdfs::new(nowhere)));
    let show = |item: &Item, asked| {
        let shown = items.preview(item, Some(&shelf.cache), asked, |_| {});
        shelf.service.wait(shown)
    };
    let mut item = shelf.item("application/pdf", b"%PDF-1.7");
    let error = show(&item, Asked::ByNobody).unwrap_err();
    assert_eq!(error.to_string(), "The program that draws it failed.");
    let technical = error.technical().unwrap();
    assert!(!technical.is_empty() && !error.to_string().contains(&technical));
    assert_eq!(shelf.service.arrived().len(), 1);
    // The file is there by then.
    assert!(show(&item, Asked::ByPerson).is_err());
    assert!(shelf.service.arrived().is_empty(), "it is fetched again");
    let mut other = shelf.item("application/pdf", b"%PDF-1.4");
    other.size = FETCHED_BY_ITSELF + 1;
    assert_eq!(show(&other, Asked::ByNobody), Ok(Preview::Large(Kind::Pdf)));
    item.size = (64 << 20) + 1;
    let why = "It is larger than the 64 MB that are shown.".to_owned();
    let unshown = Ok(Preview::Unshown(Some(why)));
    assert_eq!(show(&item, Asked::ByPerson), unshown);
    assert!(shelf.service.arrived().is_empty(), "it isn't fetched");
}

#[test]
fn a_picture_is_fetched_once_and_a_large_one_only_when_it_is_asked_for() {
    let shelf = shelf("content-once");
    let item = shelf.item("image/gif", RED);
    let first = shelf.show(&item);
    assert!(matches!(first, Ok(Preview::Picture(_))), "{first:?}");
    assert_eq!(shelf.show(&item), first);
    assert_eq!(shelf.service.arrived().len(), 1);
    let mut large = shelf.item("image/gif", &[RED, &[0; 101]].concat());
    large.size = FETCHED_BY_ITSELF + 1;
    assert_eq!(shelf.show(&large), Ok(Preview::Large(Kind::Image)));
    assert!(shelf.service.arrived().is_empty(), "it isn't asked for");
}

/// A picture of one red pixel.
const RED: &[u8] =
    b"GIF89a\x01\0\x01\0\x80\0\0\xff\0\0\0\0\0\x2c\0\0\0\0\x01\0\x01\0\0\x02\x02\x44\x01\0\x3b";

#[test]
fn a_picture_is_decoded_and_one_that_cannot_be_says_why() {
    let shelf = shelf("content-picture");
    // What it says of itself isn't believed.
    let Ok(Preview::Picture(picture)) = shelf.show(&shelf.item("image/png", RED)) else {
        panic!("it isn't a picture");
    };
    assert_eq!(picture.size(), (1, 1));
    assert_eq!(picture.levels()[0].pixels()[..], [255, 0, 0, 255]);
    let why = |bytes: &[u8]| match shelf.show(&shelf.item("image/heif", bytes)) {
        Ok(Preview::Unshown(Some(why))) => why,
        other => panic!("{other:?}"),
    };
    assert!(why(b"ftypheic").contains("no PNG"), "{}", why(b"ftypheic"));
    let huge = b"GIF89a\xff\xff\xff\xff\0\0\0\x2c\0\0\0\0\xff\xff\xff\xff\0\x02\0\x3b";
    assert!(why(huge).contains("65535 by 65535"), "{}", why(huge));
}

#[test]
fn a_file_too_long_to_decode_is_not_even_fetched() {
    let shelf = shelf("content-picture-long");
    let mut item = shelf.item("image/png", RED);
    item.size = PICTURE_LIMIT + 1;
    let shown = shelf.show(&item);
    assert!(
        matches!(&shown, Ok(Preview::Unshown(Some(why))) if why.contains("67.1\u{a0}MB")),
        "{shown:?}"
    );
    assert!(shelf.service.arrived().is_empty());
}

/// By the size of its file, whatever it is laid out as.
#[test]
fn a_text_shows_whole_by_itself_to_a_size_and_beyond_it_once_a_person_asks() {
    let shelf = shelf("content-long");
    let most = WHOLE_BY_ITSELF as usize;
    for media_type in ["text/plain", "text/markdown", "application/x-odd"] {
        let line = "a line of 20 bytes.\n";
        let mut own = line.repeat(most / line.len());
        own += &"x".repeat(most - own.len());
        let shown = shelf.text(media_type, own.as_bytes(), Asked::ByNobody);
        assert_eq!((shown.letters().len(), shown.part), (most, Part::Whole));
        own += "y";
        let shown = shelf.text(media_type, own.as_bytes(), Asked::ByNobody);
        assert_eq!(shown.part, Part::Beginning, "{media_type}");
        let letters = shown.letters();
        assert!(letters.len() <= BEGINNING && letters.len() > BEGINNING - line.len());
        assert!(letters.ends_with("bytes."), "at the end of a line");
        let shown = shelf.text(media_type, own.as_bytes(), Asked::ByPerson);
        assert_eq!((shown.letters() == own, shown.part), (true, Part::Whole));
    }
    let own = "\u{e9}".repeat(most);
    let shown = shelf.text("text/plain", own.as_bytes(), Asked::ByNobody);
    assert_eq!(shown.letters().len(), BEGINNING, "no character is cut");
}

/// The beginning is laid out as all of it is, or as much as it can be, so that a reader stays at the same letters.
#[test]
fn the_beginning_of_long_json_stays_as_it_is_when_the_rest_comes() {
    let shelf = shelf("content-long-json");
    let rows = |row: &str| row.repeat(WHOLE_BY_ITSELF as usize / row.len() + 1);
    let deep = "[".repeat(200) + &"]".repeat(200);
    let nested = "[".repeat(100) + &"1,".repeat(100) + "1" + &"]".repeat(100) + ",";
    let invalid = |note: &Option<Unlaid>| matches!(note, Some(Unlaid::Invalid(_)));
    let too_deep = |note: &Option<Unlaid>| *note == Some(Unlaid::TooDeep);
    let too_long = |note: &Option<Unlaid>| *note == Some(Unlaid::TooLong);
    let one = r#"{"a":1,"b":["é",{}]},"#;
    // What it is, its kind as it begins and whole, and what is said of it whole.
    type Case<'a> = (String, Kind, Kind, &'a dyn Fn(&Option<Unlaid>) -> bool);
    let cases: [Case<'_>; 6] = [
        (
            format!("[{}1]", rows(one)),
            Kind::Json,
            Kind::Json,
            &Option::is_none,
        ),
        (format!("[{}", rows(one)), Kind::Json, Kind::Json, &invalid),
        (
            format!("[{}{deep}]", rows(one)),
            Kind::Json,
            Kind::Json,
            &too_deep,
        ),
        (
            format!("[{}1]", rows(&nested)),
            Kind::Json,
            Kind::Json,
            &too_long,
        ),
        (rows("{\"a\": 1}\n"), Kind::Text, Kind::Text, &invalid),
        (
            format!("\"{}\"", rows("word ")),
            Kind::Json,
            Kind::Json,
            &Option::is_none,
        ),
    ];
    for (json, first, then, is_told) in cases {
        let at = &json[..20];
        let start = shelf.text("application/json", json.as_bytes(), Asked::ByNobody);
        assert_eq!((start.kind, start.part), (first, Part::Beginning), "{at}");
        assert!(start.letters().len() > BEGINNING / 3, "{at}");
        let whole = shelf.text("application/json", json.as_bytes(), Asked::ByPerson);
        assert_eq!((whole.kind, whole.part), (then, Part::Whole), "{at}");
        assert!(whole.letters().starts_with(start.letters()), "{at}");
        assert!(is_told(&whole.note), "{at} {:?}", whole.note);
        assert_eq!(start.note.is_some(), first == Kind::Text, "{at}");
    }
}

/// Its nesting makes each byte many when it is laid out: it says so, and shows as it was sent.
#[test]
fn json_that_grows_too_long_says_so() {
    let shelf = shelf("content-grown-json");
    let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
    let row = format!(
        "{}{}{},",
        "[".repeat(100),
        "1,".repeat(100) + "1",
        "]".repeat(100)
    );
    let long = format!(
        "[{}{deep}]",
        row.repeat(WHOLE_BY_ITSELF as usize * 8 / 10 / row.len())
    );
    let shown = shelf.text("application/json", long.as_bytes(), Asked::ByNobody);
    assert_eq!((shown.kind, shown.part), (Kind::Text, Part::Whole));
    assert_eq!(shown.note, Some(Unlaid::TooLong));
    assert_eq!(shown.letters(), long);
}

/// Neither the file's length nor what the service says of it is trusted for how much is read.
#[test]
fn a_text_that_is_too_long_shows_its_beginning_whoever_asks() {
    let shelf = shelf("content-too-long");
    let mut item = shelf.item("text/plain", &b"a line\n".repeat(40_000));
    item.size = WHOLE_AT_MOST + 1;
    for asked in [Asked::ByNobody, Asked::ByPerson] {
        let Ok(Preview::Text(shown)) = shelf.show_for(&item, asked) else {
            panic!("it isn't text");
        };
        assert_eq!(shown.part, Part::TooLong);
        assert!(shown.letters().len() <= BEGINNING);
    }
}

/// A table takes a hundred times its file: what it would hold is what counts, and it isn't held.
#[test]
fn a_text_that_would_take_too_much_memory_shows_its_beginning() {
    let shelf = shelf("content-heavy");
    let table = "|a|b|c|d|\n|-|-|-|-|\n".to_owned() + &"|1|2|3|4|\n".repeat(500_000);
    let shown = shelf.text("text/markdown", table.as_bytes(), Asked::ByPerson);
    assert_eq!((shown.kind, shown.part), (Kind::Markdown, Part::TooHeavy));
    assert!(shown.weight < MEMORY_LIMIT / 10);
    assert!(table.starts_with(shown.letters()));
}

/// A beginning tells what all of a file may take, if that goes on alike. It is an estimate, so all of it is offered still.
#[test]
fn what_may_take_too_much_memory_says_so_and_can_be_asked_for() {
    let shelf = shelf("content-surely-heavy");
    let head = "|No|Name|Place|Count|Note|\n|-|-|-|-:|-|\n";
    let row = "| 1017 | copper lantern | harbour | 48211 | the winter signal record |\n";
    let table = head.to_owned() + &row.repeat(WHOLE_BY_ITSELF as usize / row.len() + 1);
    let words = "The harbour kept a record of each signal, by the winter it was sent in.\n\n";
    let mixed = words.repeat(BEGINNING / 2 / words.len()) + &table;
    let first = |bytes: &str, size: u64| {
        let mut item = shelf.item("text/markdown", bytes.as_bytes());
        item.size = size;
        match shelf.show(&item) {
            Ok(Preview::Text(text)) => text,
            other => panic!("{other:?}"),
        }
    };
    let start = first(&table, WHOLE_BY_ITSELF + 1);
    let own = start.weight as f64 / start.letters().len() as f64;
    let size = |share: f64| (MEMORY_LIMIT as f64 * share / own) as u64;
    assert!(size(1.3) < WHOLE_AT_MOST, "{own} for each byte");
    for (bytes, share, may_be_heavy) in [
        (&table, 0.9, false),
        (&table, 1.3, true),
        (&mixed, 1.3, false),
    ] {
        let shown = first(bytes, size(share));
        assert_eq!(shown.may_be_heavy, may_be_heavy, "{share} of the limit");
        assert_eq!(shown.part, Part::Beginning, "an estimate refuses nothing");
        assert!(bytes.starts_with(shown.letters()));
    }
}

#[test]
fn how_far_a_text_is_read_is_told_and_one_that_is_let_go_of_is_not_read_on() {
    let shelf = shelf("content-progress");
    let bytes = b"a line\n".repeat(300_000);
    let item = shelf.item("text/plain", &bytes);
    let items = Items::new(shelf.service.client());
    let told = Mutex::new(Vec::new());
    let read = |read| told.lock().unwrap().push(read);
    let shown = shelf
        .service
        .wait(items.preview(&item, None, Asked::ByPerson, read));
    assert!(matches!(shown, Ok(Preview::Text(_))));
    let told = told.into_inner().unwrap();
    assert!(told.is_sorted() && told.len() > 2, "{told:?}");
    assert_eq!(told.last(), Some(&(bytes.len() as u64)));
}

#[test]
fn content_that_is_not_what_the_item_promises_is_neither_shown_nor_saved() {
    let store = Store::new(1, |it| it);
    let service = store.serve(|request, stream| {
        let lies = request.line.ends_with("/content");
        if lies {
            reply(stream, 200, &[("Content-Length", "5")], b"wrong");
        }
        lies
    });
    let folder = folder("content-lie");
    let shelf = Shelf {
        cache: Cache::new(folder.join("cache"), 100),
        store,
        service,
    };
    for media_type in ["text/plain", "image/png"] {
        let item = shelf.item(media_type, b"right");
        let shown = shelf.show(&item).unwrap_err();
        let is_told = matches!(
            &shown,
            mikoshi_domain::error::Error::Service(ServiceError::Corrupt(_))
        );
        assert!(is_told, "{shown:?}");
        let to = folder.join("saved");
        let items = Items::new(shelf.service.client());
        assert!(
            shelf
                .service
                .wait(items.save(&item, &to, None, |_| {}))
                .is_err()
        );
        assert!(!to.exists());
    }
}

#[test]
fn saving_says_how_far_it_is() {
    let shelf = shelf("content-saved");
    let item = shelf.item("text/plain", &[b'a'; 600_000]);
    let to = folder("content-saved-to").join("a");
    let told = Mutex::new(Vec::new());
    let items = Items::new(shelf.service.client());
    let tell = |written| told.lock().unwrap().push(written);
    shelf
        .service
        .wait(items.save(&item, &to, None, tell))
        .unwrap();
    let told = told.into_inner().unwrap();
    assert!(
        told.len() > 1 && told.is_sorted() && told.ends_with(&[600_000]),
        "{told:?}"
    );
    assert_eq!(fs::metadata(to).unwrap().len(), 600_000);
}

#[cfg(target_os = "linux")]
const NO_VIDEO: &str = "Mikoshi doesn\u{2019}t play videos on this system";

/// A helper in this folder that does as this script says.
#[cfg(target_os = "linux")]
fn scripted(folder: &std::path::Path, script: &str) -> std::io::Result<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt as _;
    let program = folder.join("helper");
    fs::write(&program, format!("#!/bin/sh\n{script}\n"))?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    Ok(program)
}

/// Items whose videos this program would decode. Nothing here opens a speaker.
fn playing(shelf: &Shelf, program: &std::path::Path) -> Items {
    let recordings = Recordings::new(Quiet::still).watched_by(Helper::at(program));
    Items::new(shelf.service.client()).playing(Some(recordings))
}

/// What nothing here plays is refused before any of it is fetched, and a person who asks again has the system asked again. An
/// ask that went wrong is no answer: it takes Play from nobody.
#[cfg(target_os = "linux")]
#[test]
fn a_kind_that_nothing_plays_is_refused_unfetched_until_the_system_plays_it() {
    let shelf = shelf("content-refused");
    let folder = folder("content-refused-programs");
    let (program, log) = (folder.join("helper"), folder.join("asked"));
    let items = playing(&shelf, &program);
    let show = |item: &Item, asked| {
        let shown = items.preview(item, Some(&shelf.cache), asked, |_| {});
        shelf.service.wait(shown)
    };
    let (sound, film) = (shelf.item("audio/aac", b"a"), shelf.item("video/mp4", b"b"));
    let refused = |why: &str| Ok(Preview::Unshown(Some(why.to_owned())));
    for asked in [Asked::ByNobody, Asked::ByPerson] {
        assert_eq!(show(&sound, asked), refused("AAC isn't played"));
        assert_eq!(show(&film, asked), refused(NO_VIDEO));
    }
    let ogg = shelf.item("audio/ogg", b"c");
    assert_eq!(
        show(&ogg, Asked::ByNobody),
        Ok(Preview::Playable(Kind::Audio, None)),
        "what needs no helper"
    );

    // One that notes each start, and ends without a word.
    scripted(&folder, &format!("echo asked >> '{}'", log.display())).unwrap();
    let starts = || fs::read_to_string(&log).map_or(0, |it| it.lines().count());
    assert_eq!(show(&film, Asked::ByNobody), refused(NO_VIDEO));
    assert_eq!(starts(), 0, "nobody asked for it again");
    assert!(shelf.service.arrived().is_empty(), "it is fetched");
    // Asked anew, and then tried.
    assert!(show(&film, Asked::ByPerson).is_err());
    assert!(starts() >= 1);
    assert_eq!(shelf.service.arrived().len(), 1);
}

/// A helper that the system can't load, for want of GStreamer, exits with 127. That is known before the file is fetched, with
/// all that such a file takes.
#[cfg(target_os = "linux")]
#[test]
fn a_system_without_gstreamer_is_told_all_that_it_takes_before_the_fetch() {
    let shelf = shelf("content-library");
    let program = scripted(&folder("content-library-programs"), "exit 127").unwrap();
    let items = playing(&shelf, &program);
    for media_type in ["video/mp4", "audio/aac"] {
        let item = shelf.item(media_type, b"b");
        for asked in [Asked::ByNobody, Asked::ByPerson] {
            let shown = items.preview(&item, Some(&shelf.cache), asked, |_| {});
            let Err(Error::Unplayed(why)) = shelf.service.wait(shown) else {
                panic!("{media_type} isn't refused");
            };
            let packages = native_video::packages::here(media_type);
            assert_eq!(why.helps, Helps::Installing(packages), "{media_type}");
        }
    }
    assert!(shelf.service.arrived().is_empty(), "it is fetched");
}

/// A system that takes long to say what it plays keeps nobody waiting, and Play stands meanwhile.
#[cfg(target_os = "linux")]
#[test]
fn a_system_that_doesnt_say_what_it_plays_leaves_play() {
    let shelf = shelf("content-unsaid");
    let program = scripted(&folder("content-unsaid-programs"), "exec sleep 5").unwrap();
    let items = playing(&shelf, &program);
    let film = shelf.item("video/mp4", b"b");
    let begun = std::time::Instant::now();
    let shown = items.preview(&film, None, Asked::ByNobody, |_| {});
    assert_eq!(
        shelf.service.wait(shown),
        Ok(Preview::Playable(Kind::Video, None))
    );
    assert!(begun.elapsed() < std::time::Duration::from_secs(4));
}

/// What most videos of a type need and the system lacks is said before the fetch, with all that is to be installed, and Play
/// stands: this one may hold something else, and then it plays.
#[cfg(target_os = "linux")]
#[test]
fn the_decoder_that_most_of_its_kind_need_is_said_to_be_missing_before_the_fetch() {
    use native_video::wire::{Said, Track, VERSION};
    use native_video::{Kind as Decoded, Kinds, Outlook};
    let shelf = shelf("content-doubted");
    let folder = folder("content-doubted-programs");
    let has = vec![Decoded::Mp4, Decoded::Vp9, Decoded::Aac];
    let says = |name: &str, said: &[Said]| {
        let mut bytes = Vec::new();
        for it in said {
            it.write(&mut bytes).unwrap();
        }
        let path = folder.join(name);
        fs::write(&path, bytes).unwrap();
        path.display().to_string()
    };
    let hello = Said::Hello(VERSION);
    let kinds = says("kinds", &[hello.clone(), Said::Kinds(has.clone())]);
    let ready = Said::Ready {
        length: Some(std::time::Duration::from_secs(9)),
        picture: Track::Plays,
        sound: Track::None,
    };
    let plays = says("plays", &[hello, ready]);
    let script = format!("[ \"$1\" ] && exec cat '{kinds}'\ncat '{plays}'\nexec sleep 20");
    let items = playing(&shelf, &scripted(&folder, &script).unwrap());
    let show = |item: &Item, asked| {
        let shown = items.preview(item, Some(&shelf.cache), asked, |_| {});
        shelf.service.wait(shown)
    };
    let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let Outlook::Unlikely(missing) = Kinds::new(&has, &release).of("video/mp4") else {
        panic!("H.264 is there");
    };
    let packages = missing.packages.clone();
    let film = shelf.item("video/mp4", b"b");
    let Ok(Preview::Playable(Kind::Video, Some(doubt))) = show(&film, Asked::ByNobody) else {
        panic!("nothing is said");
    };
    assert_eq!(doubt.to_string(), "this system has no H.264 decoder");
    assert_eq!(doubt.helps, Helps::Installing(packages));
    let webm = shelf.item("video/webm", b"w");
    assert!(shelf.service.arrived().is_empty(), "it is fetched");
    // A person plays it all the same.
    let Ok(Preview::Recording(playing)) = show(&film, Asked::ByPerson) else {
        panic!("it isn't open");
    };
    assert!(playing.now().film.is_some());
    assert_eq!(shelf.service.arrived().len(), 1);
    // This lacks what opens it, whatever is in it.
    let shown = show(&webm, Asked::ByPerson);
    assert!(matches!(shown, Err(Error::Unplayed(_))), "{shown:?}");
    assert!(shelf.service.arrived().is_empty(), "it is fetched");
}

/// One piece of work at a time: what a person plays waits behind an ask that hangs, then takes its own time, and ends.
#[cfg(target_os = "linux")]
#[test]
fn a_helper_that_hangs_holds_up_a_video_for_two_of_its_times_at_the_most() {
    let shelf = shelf("content-hung");
    let folder = folder("content-hung-programs");
    let log = folder.join("asked");
    let script = format!("echo asked >> '{}'\nexec sleep 60", log.display());
    let slowest = std::time::Duration::from_secs(2);
    let helper = Helper::at(scripted(&folder, &script).unwrap()).within(slowest);
    let recordings = Recordings::new(Quiet::still).watched_by(helper);
    let items = Items::new(shelf.service.client()).playing(Some(recordings));
    let film = shelf.item("video/mp4", b"b");
    let begun = std::time::Instant::now();
    let shown = items.preview(&film, Some(&shelf.cache), Asked::ByPerson, |_| {});
    let shown = shelf.service.wait(shown);
    assert!(matches!(shown, Err(Error::Unplayed(_))), "{shown:?}");
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 2);
    assert!(begun.elapsed() >= slowest * 2, "one after the other");
    assert!(begun.elapsed() < std::time::Duration::from_secs(30));
}

/// An MP4 with one sound, described before the sound itself, whose encoding has this number.
fn mp4(encoding: u8) -> Vec<u8> {
    let boxed = |kind: &[u8; 4], body: &[u8]| {
        let length = u32::try_from(body.len() + 8).unwrap_or(0).to_be_bytes();
        [&length[..], kind, body].concat()
    };
    let settings = [4, 13, encoding, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let esds = [&[0, 0, 0, 0, 3, 18, 0, 0, 0][..], &settings].concat();
    let entry = [&[0; 28][..], &boxed(b"esds", &esds)].concat();
    let mut body = [&[0; 8][..], &boxed(b"mp4a", &entry)].concat();
    for kind in [b"stsd", b"stbl", b"minf", b"mdia", b"trak", b"moov"] {
        body = boxed(kind, &body);
    }
    [
        boxed(b"ftyp", b"M4A \0\0\0\0"),
        body,
        boxed(b"mdat", &[0; 300_000]),
    ]
    .concat()
}

/// Its type doesn't say so, and its beginning does.
#[test]
fn an_m4a_in_aac_that_nothing_plays_is_not_fetched_whole() {
    let shelf = shelf("content-m4a");
    let items = playing(&shelf, std::path::Path::new("/nowhere/at/all"));
    let (aac, mp3) = (0x40, 0x6B);
    for (encoding, fetches) in [(aac, 1), (mp3, 2)] {
        let item = shelf.item("audio/mp4", &mp4(encoding));
        let show = |asked| {
            let shown = items.preview(&item, Some(&shelf.cache), asked, |_| {});
            shelf.service.wait(shown)
        };
        // Such a file is mostly in AAC, so that is said beforehand.
        let doubt = Some(Fault::AAC.into());
        let playable = Preview::Playable(Kind::Audio, doubt);
        assert_eq!(show(Asked::ByNobody), Ok(playable));
        assert!(shelf.service.arrived().is_empty());
        let shown = show(Asked::ByPerson);
        assert_eq!(shelf.service.arrived().len(), fetches, "{shown:?}");
        if encoding == aac {
            let why = "AAC isn't played".to_owned();
            assert_eq!(shown, Ok(Preview::Unshown(Some(why))));
        }
    }
}
