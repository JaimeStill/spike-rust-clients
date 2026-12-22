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
