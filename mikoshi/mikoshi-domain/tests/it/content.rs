//! Content is shown as what it is, whatever it says of itself, and saved only whole.

use crate::support;

use std::fs;
use std::sync::Mutex;

use crate::support::uploads::folder;
use mikoshi_domain::content::{Preview, TEXT_LIMIT, Text};
use mikoshi_domain::items::{Item, Items};
use mikoshi_fixture::server::reply;
use mikoshi_fixture::store::Store;
use native_core::content::Kind;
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
        let items = Items::new(self.service.client());
        self.service
            .wait(items.preview(item, Some(&self.cache), 100, |_| {}))
    }
}

fn text(kind: Kind, text: &str) -> Preview {
    Preview::Text(Text {
        kind,
        text: text.to_owned(),
        is_whole: true,
        note: None,
    })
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
    assert_eq!((broken.kind, &*broken.text), (Kind::Text, "{"));
    assert!(broken.note.unwrap().contains("isn't JSON"));
    assert_eq!(
        show("application/x-odd", b"words"),
        text(Kind::Text, "words")
    );
    assert_eq!(show("application/x-odd", b"\0\x01"), Preview::Unshown);
}

#[test]
fn what_a_player_opens_is_fetched_once_into_a_file() {
    let shelf = shelf("content-media");
    let item = shelf.item("audio/flac", b"fLaC...");
    let first = shelf.show(&item).unwrap();
    let Preview::File { kind, path } = &first else {
        panic!("{first:?}");
    };
    assert_eq!(
        (*kind, fs::read(path).unwrap()),
        (Kind::Audio, b"fLaC...".to_vec())
    );
    assert_eq!(shelf.show(&item), Ok(first));
    assert_eq!(shelf.service.arrived().len(), 1);
    let large = shelf.item("video/mp4", &[7; 101]);
    assert_eq!(shelf.show(&large), Ok(Preview::Large(Kind::Video)));
    assert!(shelf.service.arrived().is_empty(), "it isn't asked for");
}

#[test]
fn a_long_text_is_cut_and_says_so() {
    let shelf = shelf("content-long");
    let long = format!("[{}", "\u{e9}".repeat(TEXT_LIMIT / 2));
    let Ok(Preview::Text(shown)) = shelf.show(&shelf.item("application/json", long.as_bytes()))
    else {
        panic!("it isn't text");
    };
    assert_eq!(shown.kind, Kind::Text, "a part of JSON can't be laid out");
    assert!(!shown.is_whole);
    assert_eq!(shown.text.len(), TEXT_LIMIT - 1, "no character is cut");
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
