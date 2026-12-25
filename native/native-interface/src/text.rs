//! PROBE: words that a page says, which are lent and never copied.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

/// Words that a page says. To clone it copies none of them, and two that are one are equal at once, however long.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Text(Arc<str>);

impl Text {
    /// The words.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
macro_rules! from {
    ($($from:ty),*) => {$(impl From<$from> for Text {
        fn from(it: $from) -> Self {
            Self(it.into())
        }
    })*};
}
from!(&str, String, Arc<str>, Box<str>);
impl From<&Text> for Text {
    fn from(it: &Text) -> Self {
        it.clone()
    }
}
impl From<&String> for Text {
    fn from(it: &String) -> Self {
        it.as_str().into()
    }
}
impl From<Text> for String {
    fn from(it: Text) -> Self {
        it.as_str().to_owned()
    }
}
impl From<&Text> for String {
    fn from(it: &Text) -> Self {
        it.as_str().to_owned()
    }
}
macro_rules! equal {
    ($($to:ty),*) => {$(
        impl PartialEq<$to> for Text {
            fn eq(&self, other: &$to) -> bool {
                let other: &str = other;
                self.as_str() == other
            }
        }
        impl PartialEq<Text> for $to {
            fn eq(&self, other: &Text) -> bool {
                other == self
            }
        }
    )*};
}
equal!(str, &str, String);
impl FromIterator<Text> for String {
    fn from_iter<T: IntoIterator<Item = Text>>(all: T) -> Self {
        all.into_iter().map(Self::from).collect()
    }
}
