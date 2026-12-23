//! An item's content: what it is shown as, and getting it onto a disk.
//!
//! The service sends content whole and reads no ranges of it, so what is played is fetched into a file first.
//! Whatever is written is checked against the length and the digest that the item promises.

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use native_core::content::{Kind, Unlaid, decode, format_json, sniff};
use native_core::error::Error as ServiceError;
use native_http::cache::Cache;
use native_http::digest::Digest;
use native_http::download::{Download, Promise};
use native_http::leftovers::Leftovers;
use native_http::runtime::Wanted;
use native_markdown::{Document, Form, Unread};
use native_picture::Picture;

use crate::error::Error;
use crate::items::{Item, Items};

/// The longest text that is shown whole by itself, by the size of its file: what opens in every shape before a person
/// notices (`docs/foundation-proof.md`).
pub const WHOLE_BY_ITSELF: u64 = 1 << 20;
/// The longest text that is shown whole when a person asks for it.
pub const WHOLE_AT_MOST: u64 = 32 << 20;
/// How much of a longer one shows, its beginning.
pub const BEGINNING: usize = 128 << 10;
/// The most memory that a text takes as it shows, by [`Document::weight`], since how much one takes follows from its shape:
/// a table's cells take a hundred times their letters. It is the limit too of all that a client keeps to come back to,
/// with what shows. While one is read, it may take as much beside them.
pub const MEMORY_LIMIT: usize = 512 << 20;
/// The longest content that is no text and is fetched into a file without being asked for.
pub const FETCHED_BY_ITSELF: u64 = 32 << 20;
/// How much of content of an unknown type is looked at.
const SNIFF_LIMIT: usize = 1 << 20;

/// The longest file that a picture is decoded from. What a picture may be itself is for [`native_picture`] to say.
pub const PICTURE_LIMIT: u64 = 64 << 20;

/// An item's content, ready to show.
#[derive(Debug, Clone, PartialEq)]
pub enum Preview {
    /// There is nothing in it.
    Empty,
    /// Text.
    Text(Text),
    /// A picture.
    Picture(Picture),
    /// A kind that this client doesn't show yet, though it will. Nothing of it is fetched. It can be saved.
    NotYet(Kind),
    /// Too large to fetch without being asked to.
    Large(Kind),
    /// Nothing this client can show, and why where there is more to say than that. It can be saved.
    Unshown(Option<String>),
}

/// Text to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// How: as it is, as Markdown, or as JSON.
    pub kind: Kind,
    /// What it reads as. JSON is laid out already. It is one and the same for as long as it is this text, so whoever shows it
    /// knows by that whether it is another, and needn't compare the letters.
    pub document: Arc<Document>,
    /// How much memory that takes.
    pub weight: usize,
    /// How much of the file it is.
    pub part: Part,
    /// Why JSON shows as it was sent.
    pub note: Option<Unlaid>,
}

/// How much of a file a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// All of it.
    Whole,
    /// Its beginning, since it is longer than is shown unasked. A person can ask for all of it.
    Beginning,
    /// Its beginning, since it is longer than [`WHOLE_AT_MOST`].
    TooLong,
    /// Its beginning, since all of it would take more than [`MEMORY_LIMIT`].
    TooHeavy,
}

/// Who asked for content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// Nobody: it shows because its item does.
    ByNobody,
    /// A person, for this very content: what is large is read too.
    ByPerson,
}

impl Text {
    /// Reads a text, while it `is_wanted`.
    pub fn read(
        kind: Kind,
        text: String,
        part: Part,
        note: Option<Unlaid>,
        is_wanted: impl Fn() -> bool,
    ) -> Result<Self, Unread> {
        let form = match kind {
            Kind::Markdown => Form::Markdown,
            _ => Form::File,
        };
        let document = Document::read_all(form, text, MEMORY_LIMIT, is_wanted)?;
        Ok(Self {
            kind,
            weight: document.weight(),
            document: Arc::new(document),
            part,
            note,
        })
    }

    /// Its letters.
    pub fn letters(&self) -> &str {
        self.document.source()
    }
}

impl Item {
    /// What its content has to turn out to be.
    pub fn promise(&self) -> Promise {
        Promise {
            length: self.size,
            digest: Digest::from(*self.sha256.as_bytes()),
        }
    }
}

/// Queries of content, which change nothing in the service.
impl Items {
    /// Reads `item`'s content to show it. What is large is read only for a person who asked, and otherwise a text shows its
    /// beginning. What is no text is fetched into `cache`, unless it is there. Without a cache it fails. `read` is told how
    /// many bytes have come. What wouldn't show isn't fetched at any length. Dropping this ends the reading.
    pub async fn preview(
        &self,
        item: &Item,
        cache: Option<&Cache>,
        asked: Asked,
        read: impl Fn(u64),
    ) -> Result<Preview, Error> {
        if item.size == 0 {
            return Ok(Preview::Empty);
        }
        let kind = Kind::of(&item.media_type);
        if kind.is_text() || kind == Kind::Unknown {
            return self.read_text(item, kind, asked, read).await;
        }
        if matches!(kind, Kind::Pdf | Kind::Audio | Kind::Video) {
            return Ok(Preview::NotYet(kind));
        }
        let Some(cache) = cache else {
            let detail = "there is no folder to fetch it into".to_owned();
            return Err(ServiceError::File(detail).into());
        };
        if kind == Kind::Image && item.size > PICTURE_LIMIT {
            let most = PICTURE_LIMIT >> 20;
            let why = format!("it is larger than the {most} MiB that are decoded");
            return Ok(Preview::Unshown(Some(why)));
        }
        let promise = item.promise();
        if let Some(path) = cache.find(&promise).await? {
            return self.decoded(path).await;
        }
        if item.size > FETCHED_BY_ITSELF && asked == Asked::ByNobody {
            return Ok(Preview::Large(kind));
        }
        let path = cache.put(self.open(item).await?, promise, read).await?;
        self.decoded(path).await
    }

    /// The picture in the file.
    async fn decoded(&self, path: PathBuf) -> Result<Preview, Error> {
        let decode = move |wanted: &Wanted| {
            let mut bytes = Vec::new();
            File::open(&path)
                .and_then(|file| file.take(PICTURE_LIMIT).read_to_end(&mut bytes))
                .map_err(|error| ServiceError::File(error.to_string()))?;
            Ok(native_picture::read_while(&bytes, || wanted.is_so()))
        };
        Ok(match self.bench().run(decode).await? {
            Ok(picture) => Preview::Picture(picture),
            Err(why) => Preview::Unshown(Some(why.to_string())),
        })
    }

    /// Writes `item`'s content to the file `to`, which is replaced once all of it has arrived and is what the
    /// item promises. A person chooses `to`: [`safe_name`](native_http::file::safe_name) makes a name to suggest
    /// out of the item's. `written` is told how many bytes have come.
    ///
    /// What a crash leaves of it is for `leftovers` to remove.
    pub async fn save(
        &self,
        item: &Item,
        to: &Path,
        leftovers: Option<&Leftovers>,
        written: impl Fn(u64),
    ) -> Result<(), Error> {
        let download = self.open(item).await?;
        let saved = download.save(to, item.promise(), leftovers, written);
        Ok(saved.await?)
    }

    async fn open(&self, item: &Item) -> Result<Download, Error> {
        let path = ["items", &item.id.to_string(), "content"];
        Ok(self.client().download(&path).await?)
    }

    async fn read_text(
        &self,
        item: &Item,
        kind: Kind,
        asked: Asked,
        read: impl Fn(u64),
    ) -> Result<Preview, Error> {
        let part = match asked {
            _ if item.size <= WHOLE_BY_ITSELF => Part::Whole,
            _ if item.size > WHOLE_AT_MOST => Part::TooLong,
            Asked::ByPerson => Part::Whole,
            Asked::ByNobody => Part::Beginning,
        };
        let content = self.open(item).await?;
        let bytes = match (part, kind) {
            (Part::Whole, _) => content.whole(item.promise(), read).await?,
            (_, Kind::Unknown) => content.start(SNIFF_LIMIT).await?.0,
            _ => content.start(BEGINNING).await?.0,
        };
        let read = move |wanted: &Wanted| {
            show(bytes, kind, part, &|| wanted.is_so()).ok_or_else(|| {
                let detail = "nobody waits for it any more".to_owned();
                ServiceError::File(detail)
            })
        };
        Ok(self.bench().run(read).await?)
    }
}

/// What bytes show as that are a text, or may be: all of a file, or its beginning. Nothing, once nobody wants it any more.
fn show(bytes: Vec<u8>, kind: Kind, part: Part, is_wanted: &dyn Fn() -> bool) -> Option<Preview> {
    let is_whole = part == Part::Whole;
    let text = match kind {
        Kind::Unknown => match sniff(&bytes, is_whole) {
            Some(text) => text,
            None => return Some(Preview::Unshown(None)),
        },
        _ => decode(&bytes, is_whole),
    };
    drop(bytes);
    if !is_wanted() {
        return None;
    }
    let (kind, text, note) = match kind {
        Kind::Json if is_whole => match format_json(&text) {
            Ok(laid_out) => (Kind::Json, laid_out, None),
            Err(why) => (Kind::Text, text, Some(why)),
        },
        Kind::Markdown => (Kind::Markdown, text, None),
        _ => (Kind::Text, text, None),
    };
    let beginning = start_of(&text, is_whole).to_owned();
    let text = if is_whole { text } else { beginning.clone() };
    let mut shown = Text::read(kind, text, part, note.clone(), is_wanted);
    if shown == Err(Unread::TooMuch) {
        shown = Text::read(kind, beginning, Part::TooHeavy, note, is_wanted);
    }
    match shown {
        Ok(text) => Some(Preview::Text(text)),
        Err(Unread::Stopped) => None,
        Err(why @ Unread::TooMuch) => Some(Preview::Unshown(Some(why.to_string()))),
    }
}

/// As much of a text as is its beginning, up to the end of a line where one ends in the second half of that. All of it, where
/// it is all there is and no longer than that.
fn start_of(text: &str, is_whole: bool) -> &str {
    if is_whole && text.len() <= BEGINNING {
        return text;
    }
    let start = &text[..text.floor_char_boundary(BEGINNING)];
    let line = start.rfind('\n').filter(|line| *line > BEGINNING / 2);
    line.map_or(start, |line| &start[..line])
}
