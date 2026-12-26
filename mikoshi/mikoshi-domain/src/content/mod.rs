//! An item's content: what it is shown as, and getting it onto a disk.
//!
//! The service sends content whole and reads no ranges of it, so what is played is fetched into a file first.
//! Whatever is written is checked against the length and the digest that the item promises.
//!
//! [`copy`] opens a copy of it in a program of the person's own.
//!
//! [`kind`] says what content is shown as, and [`json`] lays it out where it is JSON. Both take what they are given and
//! know nothing of items.

pub mod copy;
pub mod json;
pub mod kind;
#[cfg(feature = "testing")]
pub mod made;
pub mod pdf;
pub mod recording;

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use native_core::error::Error as ServiceError;
use native_http::cache::Cache;
use native_http::digest::Digest;
use native_http::download::{Download, Promise};
use native_http::file::safe_name;
use native_http::leftovers::Leftovers;
use native_http::runtime::Wanted;
use native_markdown::{Document, Form, Unread};
use native_picture::Picture;

use crate::error::Error;
use crate::items::{Item, Items, size_in_words};
use json::{Unlaid, format_json, format_json_start};
use kind::{Kind, decode, sniff};
use pdf::{Pdf, Pdfs};
use recording::{Recording, Trouble, Typed};

/// The longest text that is shown whole by itself, by the size of its file: what opens in every shape before a person
/// notices (`docs/foundation-proof.md`).
pub const WHOLE_BY_ITSELF: u64 = 1 << 20;
/// The longest text that is shown whole when a person asks for it.
pub const WHOLE_AT_MOST: u64 = 32 << 20;
/// The longest that JSON is laid out to, which makes it longer than its file: as long as a file that shows.
pub const LAID_OUT_AT_MOST: usize = WHOLE_AT_MOST as usize;
/// How much of a longer one shows, its beginning.
pub const BEGINNING: usize = 128 << 10;
/// The most that a text may weigh as it shows, by [`Document::weight`], since how much one takes follows from its shape: a
/// table's cells take a hundred times their letters. It is the limit too of all that a client keeps to come back to, with
/// what shows.
///
/// That is an estimate, and not what the process holds: at the limit that is some 850 MB with a tool listening, whose tree
/// the system's library keeps in the process, and up to 500 more while another text is read (`docs/foundation-proof.md`).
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
    /// A PDF, whose pages are drawn as they come into view.
    Pdf(Box<Pdf>),
    /// A recording that plays, or may, and what speaks against it by its media type, where something does. Nothing of it is
    /// fetched until a person asks for it.
    Playable(Kind, Option<Trouble>),
    /// A recording that a person asked for, whole and open.
    Recording(Recording),
    /// A kind that this client doesn't show yet, though it will. Nothing of it is fetched. It can be saved.
    NotYet(Kind),
    /// Too large to fetch without being asked to.
    Large(Kind),
    /// Nothing this client can show, and why where there is more to say than that. It can be saved.
    Unshown(Option<String>),
}

impl Preview {
    /// Whether nothing of it can be shown, whatever a person asks for: saving it is all there is to do.
    pub fn is_unshown(&self) -> bool {
        matches!(self, Self::NotYet(_) | Self::Unshown(_))
    }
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
    /// Why JSON shows as it was sent: all of it where the kind is text, or else what follows its beginning, which showed
    /// laid out before the rest was read, so that a reader's place holds.
    pub note: Option<Unlaid>,
    /// Whether all of it would take more than [`MEMORY_LIMIT`] if it went on as it begins. That is an estimate, and only
    /// reading all of it says whether it does.
    pub may_be_heavy: bool,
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
    /// Its beginning, since all of it was read and would take more than [`MEMORY_LIMIT`].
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
            may_be_heavy: false,
        })
    }

    /// Its letters.
    pub fn letters(&self) -> &str {
        self.document.source()
    }
}

impl Item {
    /// The name that a file of its content is saved by, unless the person gives it another: its own, which anybody may have given
    /// it, made one that a file can have on any system.
    pub fn file_name(&self) -> String {
        safe_name(&self.name, "item")
    }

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
        if kind == Kind::Closed {
            return Ok(Preview::Unshown(None));
        }
        let has_none = match kind {
            Kind::Pdf => self.pdfs().is_none(),
            Kind::Audio | Kind::Video => self.recordings().is_none(),
            _ => false,
        };
        if has_none {
            return Ok(Preview::NotYet(kind));
        }
        if let (Kind::Audio | Kind::Video, Some(recordings)) = (kind, self.recordings()) {
            let file = Typed {
                media_type: &item.media_type,
                length: item.size,
                is_video: kind == Kind::Video,
            };
            let doubt = match recordings.outlook(&file, asked).await {
                Ok(doubt) => doubt,
                Err(why) => return why.shown(),
            };
            if asked == Asked::ByNobody {
                return Ok(Preview::Playable(kind, doubt));
            }
            // Of a sound the beginning may say so. All of it would be fetched for nothing.
            if let Some(why) = doubt.filter(|_| kind == Kind::Audio) {
                let (start, _) = self.open(item).await?.start(BEGINNING).await?;
                if native_sound::is_aac_in(&start) {
                    return why.shown();
                }
            }
        }
        let Some(cache) = cache else {
            let detail = "there is no folder to fetch it into".to_owned();
            return Err(ServiceError::File(detail).into());
        };
        if kind == Kind::Image && item.size > PICTURE_LIMIT {
            let most = size_in_words(PICTURE_LIMIT);
            let why = format!("it is larger than the {most} that are decoded");
            return Ok(Preview::Unshown(Some(why)));
        }
        if kind == Kind::Pdf && item.size > native_pdf::LONGEST {
            let why = native_pdf::Error::TooLong(item.size);
            return Ok(Preview::Unshown(Some(why.to_string())));
        }
        let promise = item.promise();
        if let Some(path) = cache.find(&promise).await? {
            return self.opened(kind, path).await;
        }
        if item.size > FETCHED_BY_ITSELF && asked == Asked::ByNobody {
            return Ok(Preview::Large(kind));
        }
        let path = cache.put(self.open(item).await?, promise, read).await?;
        self.opened(kind, path).await
    }

    /// What is in the file, by its kind.
    async fn opened(&self, kind: Kind, path: PathBuf) -> Result<Preview, Error> {
        match (kind, self.pdfs(), self.recordings()) {
            (Kind::Pdf, Some(pdfs), _) => pages_of(pdfs.clone(), path).await,
            (Kind::Audio | Kind::Video, _, Some(recordings)) => {
                recordings.open(path, kind == Kind::Video).await
            }
            _ => self.decoded(path).await,
        }
    }

    /// The picture in the file.
    async fn decoded(&self, path: PathBuf) -> Result<Preview, Error> {
        let decode = move |wanted: &Wanted| {
            let mut bytes = Vec::new();
            File::open(&path)
                .and_then(|file| file.take(PICTURE_LIMIT).read_to_end(&mut bytes))
                .map_err(|_| {
                    let detail = "the picture that was fetched can't be read any more";
                    ServiceError::File(detail.to_owned())
                })?;
            Ok(native_picture::read_while(&bytes, || wanted.is_so()))
        };
        Ok(match self.bench().run(decode).await? {
            Ok(picture) => Preview::Picture(picture),
            Err(why) => Preview::Unshown(Some(why.to_string())),
        })
    }

    /// Writes `item`'s content to the file `to`, which is replaced once all of it has arrived and is what the
    /// item promises. A person chooses `to`: [`Item::file_name`] is the name to suggest.
    /// `written` is told how many bytes have come.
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
        let size = item.size;
        let read = move |wanted: &Wanted| {
            show(bytes, (kind, size), part, &|| wanted.is_so()).ok_or_else(|| {
                let detail = "nobody waits for it any more".to_owned();
                ServiceError::File(detail)
            })
        };
        Ok(self.bench().run(read).await?)
    }
}

/// The PDF in the file, with the size of each page and none drawn. What may do better another time is an error, which a
/// person may ask for again.
async fn pages_of(Pdfs { program, bench }: Pdfs, path: PathBuf) -> Result<Preview, Error> {
    let opened = bench.run(move |wanted| {
        let file = File::open(path).map_err(|_| {
            let detail = "the file that was fetched can't be read any more";
            ServiceError::File(detail.to_owned())
        })?;
        let file = Arc::new(file);
        let outline = program.sizes(Arc::clone(&file), || wanted.is_so());
        Ok(outline.map(|outline| Pdf::read(file, outline)))
    });
    match opened.await? {
        Ok(pdf) => Ok(Preview::Pdf(Box::new(pdf))),
        Err(why) if why.may_pass() => Err(Error::Undrawn(why)),
        Err(why) => Ok(Preview::Unshown(Some(why.to_string()))),
    }
}

/// What bytes show as that are a text, or may be: all of a file of this size, or its beginning. Nothing, once nobody wants
/// it any more.
fn show(
    bytes: Vec<u8>,
    (kind, size): (Kind, u64),
    part: Part,
    is_wanted: &dyn Fn() -> bool,
) -> Option<Preview> {
    let is_whole = part == Part::Whole;
    // What showed before of a text that a person asked for all of, which has to stay as it was.
    let first = &bytes[..bytes.len().min(BEGINNING)];
    let had_start = !is_whole || bytes.len() as u64 > WHOLE_BY_ITSELF;
    let laid_out = (kind == Kind::Json && had_start)
        .then(|| format_json_start(&decode(first, false), BEGINNING));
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
    let as_sent = start_of(&text, is_whole);
    let start = match &laid_out {
        Some(Ok(start)) => start.text.as_str(),
        _ => as_sent,
    }
    .to_owned();
    let read = match &laid_out {
        Some(Ok(start)) => start.read,
        _ => start.len(),
    };
    let (kind, text, note) = match (kind, laid_out) {
        (Kind::Json, Some(Err(why))) => (Kind::Text, text, Some(why)),
        (Kind::Json, laid_out) if is_whole => {
            match (format_json(&text, LAID_OUT_AT_MOST), laid_out) {
                (Ok(all), _) => (Kind::Json, all, None),
                (Err(why), Some(Ok(start))) => (Kind::Json, start.with_rest(&text), Some(why)),
                (Err(why), _) => (Kind::Text, text, Some(why)),
            }
        }
        (Kind::Json | Kind::Markdown, _) => (kind, text, None),
        _ => (Kind::Text, text, None),
    };
    let text = if is_whole { text } else { start.clone() };
    let mut shown = Text::read(kind, text, part, note.clone(), is_wanted);
    if shown == Err(Unread::TooMuch) {
        let note = note.filter(|_| kind == Kind::Text);
        shown = Text::read(kind, start, Part::TooHeavy, note, is_wanted);
    }
    match shown {
        Ok(mut text) => {
            text.may_be_heavy =
                part == Part::Beginning && weighs(text.weight, read, size) > MEMORY_LIMIT as u128;
            Some(Preview::Text(text))
        }
        Err(Unread::Stopped) => None,
        Err(why @ Unread::TooMuch) => Some(Preview::Unshown(Some(why.to_string()))),
    }
}

/// How much memory all of a file would take if it went on as it begins, whose first bytes, this many, take this much. In a
/// file that is alike all through that is right to 4 in 100 (`docs/foundation-proof.md`). One may begin with what weighs most,
/// as a table before words, so it says what to expect, and refuses nothing.
fn weighs(weight: usize, read: usize, size: u64) -> u128 {
    weight as u128 * u128::from(size) / read.max(1) as u128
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
