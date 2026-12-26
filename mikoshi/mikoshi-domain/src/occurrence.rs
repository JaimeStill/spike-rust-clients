//! Where a text occurs in an item's content, as a search's hits and an analysis's citations name it.

use serde::Deserialize;

use crate::digest::Sha256;
use crate::id::ItemId;
use crate::word::words;

words! {
    /// The kind of source a chunk's text comes from.
    pub enum SourceKind {
        /// The content's own text.
        Output = "output",
        /// The content's metadata.
        Metadata = "metadata",
        /// What a vision model saw.
        Vision = "vision",
        /// What was said in a recording.
        Transcript = "transcript",
    }
}

/// Which source a text that stands in several of an item's is said to be from: the one that says most of what the file itself
/// holds.
const FIRST: [SourceKind; 4] = [
    SourceKind::Output,
    SourceKind::Transcript,
    SourceKind::Vision,
    SourceKind::Metadata,
];

/// What a person is told of a text by its source. Only two of them are the file's own words, and of one that this client
/// doesn't know nothing is claimed but that the service has it.
impl SourceKind {
    /// The one to tell of, where a text is from these.
    pub(crate) fn told<'a>(sources: impl Iterator<Item = &'a Self>) -> Self {
        let place = |it: &&Self| FIRST.iter().position(|own| own == *it);
        let told = sources.min_by_key(|it| place(it).unwrap_or(FIRST.len()));
        told.cloned().unwrap_or_else(|| String::new().into())
    }

    /// Where a match is, beside its name in a list.
    pub fn place(&self) -> &'static str {
        match self {
            Self::Output => "in content",
            Self::Metadata => "in details",
            Self::Vision => "in description",
            Self::Transcript => "in transcript",
            Self::Unknown(_) => "in index",
        }
    }

    /// Whose words a passage is, over it.
    pub fn whose(&self) -> &'static str {
        match self {
            Self::Output => "As Mikoshi read it in this file.",
            Self::Metadata => "From what Mikoshi keeps about this file.",
            Self::Vision => "As Mikoshi describes it.",
            Self::Transcript => "As Mikoshi heard it in this file.",
            Self::Unknown(_) => "From what Mikoshi has on this file.",
        }
    }
}

/// One place a text occurs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct Occurrence {
    /// The item.
    #[serde(rename = "item_id")]
    pub item: ItemId,
    /// The kind of source in it.
    pub source: SourceKind,
    /// The chunk of that source.
    pub chunk: ChunkKey,
    /// The chunk's place in the source's text.
    pub span: Span,
}

/// Names one chunk of one source's text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct ChunkKey {
    /// The SHA-256 of the source's whole text.
    pub source_text_sha256: Sha256,
    /// The chunker that cut it.
    pub chunker: u32,
    /// The chunk's index in it, counted from 0.
    pub index: u32,
}

/// A place in a source's text, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub struct Span {
    /// Its first byte.
    pub start: u64,
    /// The byte after its last.
    pub end: u64,
}
