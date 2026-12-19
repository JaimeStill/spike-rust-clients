//! The data every sample shows. See ../../README.md
pub use super::tree::Path;

/// The Markdown answer.
pub const ANSWER: &str = include_str!("../../../fixture/answer.md");

/// What a person reads instead of a region they can't open.
pub const REFUSAL: &str = "You can't read this context. Ask its owner for access.";

/// How many documents the list holds.
pub const DOCUMENTS: usize = 10_000;

/// Where the `streaming` screen stops, inside the table.
pub const STREAMING_STOP: usize = 598;

/// A document's columns.
pub struct Document {
    /// Its file name.
    pub name: String,
    /// Its size, with the unit.
    pub size: String,
    /// `ready`, `running`, or `failed`.
    pub status: &'static str,
}

/// The document in this row, counted from zero.
pub fn document(row: usize) -> Document {
    let n = row + 1;
    Document {
        name: format!("document-{n:05}.pdf"),
        size: format!("{} KB", (n * 7919) % 5000),
        status: ["failed", "ready", "running"][n % 3],
    }
}

/// How many children a context has.
pub fn child_count(path: &[u8]) -> u8 {
    match path.len() {
        0 => 12,
        1 => 8,
        2 => 5,
        _ => 0,
    }
}

/// A context's name.
pub fn context_name(path: &[u8]) -> String {
    match path {
        [] => "All contexts".into(),
        [7] => {
            let long = format!("Context 7 {}", "with a long name ".repeat(10));
            long.chars().take(120).collect()
        }
        _ => {
            let parts: Vec<String> = path.iter().map(u8::to_string).collect();
            format!("Context {}", parts.join("."))
        }
    }
}
