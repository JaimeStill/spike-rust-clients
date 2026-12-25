//! Words that a page says.

use std::fmt::{self, Debug, Display, Formatter};
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

/// Words that a page says, which are shared: a clone copies none of them. A page is asked for several times in a frame, and
/// what it says is kept beyond it, by who drives the window and for a tool. So a text of any length is made once by whoever
/// has it, kept there, and declared as a clone.
///
/// Two clones of one are equal by where they are, at once and however long. Two that were made apart are compared by their
/// words.
#[derive(Clone, Default, Eq)]
pub struct Text(Arc<str>);

impl Text {
    /// The words.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl Hash for Text {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl Debug for Text {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&*self.0, f)
    }
}

impl Display for Text {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for Text {
    fn from(it: &str) -> Self {
        Self(it.into())
    }
}

impl From<String> for Text {
    fn from(it: String) -> Self {
        Self(it.into())
    }
}

impl From<&String> for Text {
    fn from(it: &String) -> Self {
        it.as_str().into()
    }
}

impl From<Arc<str>> for Text {
    fn from(it: Arc<str>) -> Self {
        Self(it)
    }
}

/// Copies the words, for what takes no shared ones.
impl From<Text> for String {
    fn from(it: Text) -> Self {
        it.as_str().to_owned()
    }
}

/// Copies the words, for what takes no shared ones.
impl From<&Text> for String {
    fn from(it: &Text) -> Self {
        it.as_str().to_owned()
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Text {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other
    }
}
