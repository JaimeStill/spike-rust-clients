//! What stands above a message: who it is from, or which step of the work it is.

/// What a piece of a title is, which says how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// What it is.
    Name,
    /// A name from code, such as a tool's.
    Code,
    /// What matters less, such as an id.
    Quiet,
    /// That it is still under way.
    Busy,
    /// That it goes before what is under way.
    Urgent,
    /// That it ended before its time.
    Cut,
    /// That it failed.
    Failed,
}

/// What a message is called.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Title {
    /// Its pieces, in order, a space between two.
    pub pieces: Vec<(Tone, String)>,
    /// Whether the message is folded away beneath it until a person opens it.
    pub folds: bool,
}

impl Title {
    /// Its words, as a tool reads them.
    pub fn words(&self) -> String {
        let words: Vec<&str> = self
            .pieces
            .iter()
            .map(|(_, words)| words.as_str())
            .collect();
        words.join(" ")
    }
}
