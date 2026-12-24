//! What an answer was saved as, found again.
//!
//! The service takes the same answer any number of times and makes an analysis each time, so a client that lost the answer
//! to a save has to look before it saves again. An analysis holds the turn's text byte for byte, items can be asked for by
//! the digest of what they hold, and an analysis's own read names the turn it came from.

use native_core::page::PageRequest;
use native_http::digest::Digest;
use serde::Deserialize;

use super::Sessions;
use crate::digest::Sha256;
use crate::error::Error;
use crate::id::{ContextId, ItemId, SessionId};
use crate::items::{Item, ItemType, Items, Making, Provenance};

/// How many pages of items with the same text are looked through.
const PAGES: usize = 10;

/// How many of them are read, the newest first.
const READ: usize = 50;

/// A session's turns, as the service puts an analysis together from one.
#[derive(Deserialize)]
struct Written {
    turns: Vec<WrittenTurn>,
}

#[derive(Deserialize)]
struct WrittenTurn {
    seq: u32,
    items: Vec<WrittenPart>,
}

#[derive(Deserialize)]
struct WrittenPart {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    role: Option<String>,
    /// Text, or pieces of it, or whatever another kind of part holds.
    #[serde(default)]
    content: serde_json::Value,
}

impl WrittenTurn {
    /// The text the service saves: every piece the agent wrote, with nothing between them, and no refusal.
    fn text(&self) -> String {
        let is_said =
            |it: &&WrittenPart| it.kind == "message" && it.role.as_deref() == Some("assistant");
        let said = self.items.iter().filter(is_said);
        let pieces = said.flat_map(|it| it.content.as_array().into_iter().flatten());
        let texts = pieces.filter(|it| it["type"] == "output_text");
        texts.filter_map(|it| it["text"].as_str()).collect()
    }
}

impl Sessions {
    /// Every analysis that the answer of one turn of the main agent was saved as, the newest first.
    ///
    /// It fails where too many items hold the same text to look through, or one of them can't be read, since that says
    /// nothing either way.
    pub async fn saved_as(
        &self,
        context: ContextId,
        session: SessionId,
        seq: u32,
    ) -> Result<Vec<Item>, Error> {
        let path = [
            "contexts",
            &context.to_string(),
            "sessions",
            &session.to_string(),
        ];
        let written: Written = self.client.get(&path, &[]).await?;
        let turn = written.turns.iter().find(|it| it.seq == seq);
        let turn = turn.ok_or_else(|| Error::Invalid(format!("the session has no turn {seq}")))?;
        let text = Digest::of(turn.text().as_bytes());
        let items = Items::new(self.client.clone());
        let mut alike = analyses_of(&items, (*text.as_bytes()).into()).await?;
        alike.sort_by_key(|it| std::cmp::Reverse((it.created, it.id)));
        let ids: Vec<ItemId> = alike.iter().map(|it| it.id).take(READ).collect();
        let mut saved = Vec::new();
        for (_, read) in items.find_each(&ids).await {
            match read {
                Ok(read) if is_of(&read.origin, session, seq)? => saved.push(read.item),
                Ok(_) => {}
                // Deleted since it was listed.
                Err(error) if error.is_gone() => {}
                Err(error) => return Err(error),
            }
        }
        if saved.is_empty() && alike.len() > READ {
            return Err(too_many());
        }
        Ok(saved)
    }
}

/// The analyses among the items that hold this content.
async fn analyses_of(items: &Items, text: Sha256) -> Result<Vec<Item>, Error> {
    let mut found = Vec::new();
    let mut page = PageRequest::default();
    for _ in 0..PAGES {
        let read = items.of_content(text, &page).await?;
        let next = page.following(&read)?;
        for item in read.items {
            let item = item.map_err(|it| Error::Invalid(it.to_string()))?;
            found.extend((item.item_type == ItemType::Analysis).then_some(item));
        }
        let Some(next) = next else {
            return Ok(found);
        };
        page = next;
    }
    Err(too_many())
}

fn too_many() -> Error {
    Error::Invalid("too many items hold the same text to look through".to_owned())
}

/// Whether an analysis is the answer of this turn. One whose origin can't be read may be.
fn is_of(origin: &Provenance, session: SessionId, seq: u32) -> Result<bool, Error> {
    let unreadable = || Error::Invalid("an analysis of the same text can't be read".to_owned());
    let Provenance::Known(origin) = origin else {
        return Err(unreadable());
    };
    match &origin.making {
        Making::Answer { turn, .. } => Ok(origin.session == session && turn.get() == seq),
        Making::Extraction { .. } | Making::Bound { .. } => Ok(false),
        Making::Unreadable => Err(unreadable()),
    }
}
