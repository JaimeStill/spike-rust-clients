//! An item's content: what it is shown as, and getting it onto a disk.
//!
//! The service sends content whole and reads no ranges of it, so what is played is fetched into a file first.
//! Whatever is written is checked against the length and the digest that the item promises.

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use native_core::content::{Kind, decode, format_json, sniff};
use native_core::error::Error as ServiceError;
use native_http::cache::Cache;
use native_http::digest::Digest;
use native_http::download::{Download, Promise};
use native_http::leftovers::Leftovers;
use native_http::runtime::Wanted;
use native_picture::Picture;

use crate::error::Error;
use crate::items::{Item, Items};

/// The most of JSON that is read, since it has to be whole to be laid out.
pub const JSON_LIMIT: usize = 4 << 20;
/// The most of a text that is shown. A text is laid out where it shows, however long it is, but all of it is read as
/// Markdown and told to a tool in the frame that opens it, so this is what bounds that frame: the worst of ten shapes, a
/// table, takes 43 ms of the 100 that a person doesn't notice (`docs/foundation-proof.md`).
pub const TEXT_LIMIT: usize = 128 << 10;
/// How much of content of an unknown type is looked at.
const SNIFF_LIMIT: usize = 1 << 20;

/// The longest file that a picture is decoded from. What a picture may be itself is for [`native_picture`] to say.
pub const PICTURE_LIMIT: u64 = 64 << 20;

/// An item's content, ready to show.
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// How: as it is, as Markdown, or as JSON.
    pub kind: Kind,
    /// The text. JSON is laid out already. It is one and the same for as long as it is this text, so whoever shows it
    /// knows by that whether it is another, and needn't compare the letters.
    pub text: Arc<str>,
    /// Whether that is all of it.
    pub is_whole: bool,
    /// Why JSON shows as it was sent.
    pub note: Option<String>,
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
    /// Reads `item`'s content to show it. What is no text is fetched into `cache`, unless it is there, when it
    /// is at most `most` bytes long. Without a cache it fails. `read` is told how many have come. What wouldn't show
    /// isn't fetched at any length.
    pub async fn preview(
        &self,
        item: &Item,
        cache: Option<&Cache>,
        most: u64,
        read: impl Fn(u64),
    ) -> Result<Preview, Error> {
        if item.size == 0 {
            return Ok(Preview::Empty);
        }
        let kind = Kind::of(&item.media_type);
        if kind.is_text() || kind == Kind::Unknown {
            return self.read_text(item, kind).await;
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
        if item.size > most {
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

    async fn read_text(&self, item: &Item, kind: Kind) -> Result<Preview, Error> {
        let limit = match kind {
            Kind::Unknown => SNIFF_LIMIT,
            Kind::Json => JSON_LIMIT,
            _ => TEXT_LIMIT,
        };
        let (bytes, is_whole) = self.open(item).await?.start(limit).await?;
        if is_whole && Digest::of(&bytes) != item.promise().digest {
            let detail = "its digest is another".to_owned();
            return Err(ServiceError::Corrupt(detail).into());
        }
        let text = match kind {
            Kind::Unknown => match sniff(&bytes, is_whole) {
                Some(text) => text,
                None => return Ok(Preview::Unshown(None)),
            },
            _ => decode(&bytes, is_whole),
        };
        let plain = |kind, text, note| {
            let (text, is_cut) = start_of(text);
            let is_whole = is_whole && !is_cut;
            Preview::Text(Text {
                kind,
                text: text.into(),
                is_whole,
                note,
            })
        };
        Ok(match kind {
            Kind::Json if is_whole => match format_json(&text) {
                Ok(laid_out) => plain(Kind::Json, laid_out, None),
                Err(why) => plain(Kind::Text, text, Some(why)),
            },
            Kind::Markdown => plain(Kind::Markdown, text, None),
            _ => plain(Kind::Text, text, None),
        })
    }
}

/// As much of a text as is shown, up to the end of a line where one ends in the second half of that, and whether that is
/// less than all of it.
fn start_of(text: String) -> (String, bool) {
    if text.len() <= TEXT_LIMIT {
        return (text, false);
    }
    let mut end = TEXT_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let line = text[..end]
        .rfind('\n')
        .filter(|line| *line > TEXT_LIMIT / 2);
    (text[..line.unwrap_or(end)].to_owned(), true)
}
