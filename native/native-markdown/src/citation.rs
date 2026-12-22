//! What the handles in a text's brackets stand for.

use std::collections::BTreeMap;
use std::sync::Arc;

/// Where each handle that a text can cite leads, such as `h1` in `[h1]`. A handle that isn't here stays text.
///
/// CommonMark's shortcut reference link is the idiom: `[h1]` is a link where a definition says where `h1` leads. Two
/// things are ours. The brackets still show, since they are how an answer marks what it cites, and one pair may hold
/// several handles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Citations(Arc<BTreeMap<String, Cited>>);

/// What one handle stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cited {
    /// Where it leads.
    pub target: Arc<str>,
    /// What a person is told it leads to, in place of the target. Only the app says so, and never the text.
    pub about: Option<Arc<str>>,
}

impl<T: Into<Arc<str>>> From<T> for Cited {
    fn from(target: T) -> Self {
        Self {
            target: target.into(),
            about: None,
        }
    }
}

impl Citations {
    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What a handle stands for, if it is known.
    pub fn cited(&self, handle: &str) -> Option<&Cited> {
        self.0.get(handle)
    }
}

impl<H: Into<String>, T: Into<Cited>> FromIterator<(H, T)> for Citations {
    fn from_iter<A: IntoIterator<Item = (H, T)>>(all: A) -> Self {
        let all = all.into_iter();
        Self(Arc::new(
            all.map(|(handle, target)| (handle.into(), target.into()))
                .collect(),
        ))
    }
}
