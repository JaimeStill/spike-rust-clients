//! Opening a copy of an item's content in the program that a person's own system has for it.
//!
//! What a service holds comes from anybody who may upload, so only the kinds that
//! [`native_open::kind`] allows are opened, and each is looked into once more when it is here. The copy is the person's to
//! look at: what they change in it doesn't come back.

use std::path::PathBuf;

use native_http::cache::Cache;
use native_http::copies::Copies;
use native_http::file::{copy_whole, safe_name};
use native_http::runtime::called;
use native_open::kind::may_open;
use native_open::opener::Opener;

use crate::error::Error;
use crate::items::{Item, Items};

/// What the system says, for who names no other crate for it.
pub use native_open::opener::Answer;

/// Where copies lie, and what opens them.
#[derive(Debug, Clone)]
pub struct Desk {
    /// The folder of copies.
    pub copies: Copies,
    /// The person's system.
    pub opener: Opener,
}

/// How far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// So many bytes of the content have come.
    Fetched(u64),
    /// The copy is with the system, which may be asking the person which program is to open it.
    Handed,
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    /// What the system says.
    pub answer: Answer,
    /// Copies of the same content that were changed since they were opened, the latest first. None of them was opened, and
    /// each stays where it is, since it may be the person's work.
    pub changed: Vec<PathBuf>,
}

impl Handed {
    /// What a person is told of the latest copy that was changed, wherever they are told what came of it.
    pub fn kept(&self) -> Option<String> {
        let path = self.changed.first()?.display();
        Some(format!("A copy that was changed before is kept: {path}"))
    }
}

impl Item {
    /// Whether a copy of its content may be opened, by what the service says of it. Its bytes may still turn out to be
    /// something else.
    pub fn may_be_opened(&self) -> bool {
        self.size > 0 && may_open(&safe_name(&self.name, "file"), &self.media_type)
    }
}

/// A query of the service, though it opens a program here.
impl Items {
    /// Hands a copy of `item`'s content to the system to open: the one that is there, or one made of what `cache` holds, or
    /// else one that is fetched. What may not be opened isn't fetched. `told` hears how far it is. Dropped, it stops the
    /// fetching and closes the system's question, where the system lets it.
    pub async fn open_copy(
        &self,
        item: &Item,
        desk: &Desk,
        cache: Option<&Cache>,
        told: impl Fn(Step),
    ) -> Result<Handed, Error> {
        if !item.may_be_opened() {
            return Ok(Handed {
                answer: Answer::Refused,
                changed: Vec::new(),
            });
        }
        let promise = item.promise();
        let fetch = async |to: &std::path::Path| {
            let held = match cache {
                Some(cache) => cache.find(&promise).await.ok().flatten(),
                None => None,
            };
            // What was in the cache may be gone by now, and is fetched then.
            if let Some(held) = held
                && copy_whole(&held, to).await.is_ok()
            {
                return Ok(());
            }
            let written = |written| told(Step::Fetched(written));
            self.save(item, to, None, written).await
        };
        let copy = desk.copies.give(&item.name, promise, fetch).await?;
        told(Step::Handed);
        let (opener, media_type) = (desk.opener.clone(), item.media_type.clone());
        let path = copy.path;
        let answer = called(move |tell| opener.open(&path, &media_type, tell)).await?;
        Ok(Handed {
            answer,
            changed: copy.changed,
        })
    }
}
