//! Content is shown as what it is, whatever it says of itself, and saved only whole.

use crate::support;

use std::fs;
use std::sync::Mutex;

use crate::support::uploads::folder;
use mikoshi_domain::content::json::Unlaid;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::pdf::{Pdfs, Program};
use mikoshi_domain::content::{
    Asked, BEGINNING, FETCHED_BY_ITSELF, MEMORY_LIMIT, PICTURE_LIMIT, Part, Preview, Text,
    WHOLE_AT_MOST, WHOLE_BY_ITSELF,
};
use mikoshi_domain::items::{Item, Items};
use mikoshi_fixture::server::reply;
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
