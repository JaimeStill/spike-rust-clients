//! The uploads that failed where a person may not have seen it, and the one notice that says so of all of them.

use super::State;
use crate::command::NoticeKey;
use crate::kit::notices::Notice;
use crate::location::Location;
use crate::uploads::{Upload, UploadId};

/// The uploads that failed and that a notice is to say it of, in the order they came.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Stopped {
    held: Vec<(UploadId, Notice<Location>)>,
}

impl Stopped {
    /// The notice there is of them: of one what is wrong with it, and of several how many there are, since the dialog says
    /// of each why.
    fn notice(&self) -> Option<(NoticeKey, Notice<Location>)> {
        Some(match &self.held[..] {
            [] => return None,
            [(id, notice)] => (NoticeKey::Upload(*id), notice.clone()),
            [(_, first), ..] => {
                let text = format!(
                    "{} uploads stopped before they were done. Upload says why, and tries again.",
                    self.held.len()
                );
                let to = first.to.clone();
                (NoticeKey::Uploads, Notice { text, to })
            }
        })
    }
}

fn notice_of(upload: &Upload) -> Option<(UploadId, Notice<Location>)> {
    let text = upload.failure()?;
    let to = upload.place();
    Some((upload.id(), Notice { text, to }))
}

impl State {
    /// Has a notice say that this upload failed.
    pub(super) fn note_stopped(&mut self, id: UploadId) {
        let Some(own) = self.upload(id).and_then(notice_of) else {
            return;
        };
        self.stopped.held.retain(|(held, _)| *held != id);
        self.stopped.held.push(own);
        self.show_stopped();
    }

    /// Has a notice say it of every upload that failed, as the dialog goes in which each had a row: nobody knows whether
    /// the person has looked that far down.
    pub(super) fn note_all_stopped(&mut self) {
        let failed = self.uploads().iter().filter_map(notice_of);
        self.stopped.held = failed.collect();
        self.show_stopped();
    }

    /// Says it no more of an upload that goes on or is given up.
    pub(super) fn is_stopped_no_more(&mut self, id: UploadId) {
        self.stopped.held.retain(|(held, _)| *held != id);
        self.show_stopped();
    }

    /// The person has dismissed the notice `key`, which may be the one of these.
    pub(super) fn dismiss_stopped(&mut self, key: &NoticeKey) {
        if matches!(key, NoticeKey::Upload(_) | NoticeKey::Uploads) {
            self.stopped.held.clear();
            self.show_stopped();
        }
    }

    /// Brings the one notice to what it is to say now.
    fn show_stopped(&mut self) {
        let notice = self.stopped.notice();
        let own = notice.as_ref().map(|(key, _)| key);
        let is_old = |key: &NoticeKey| {
            matches!(key, NoticeKey::Upload(_) | NoticeKey::Uploads) && Some(key) != own
        };
        let old = self.notices.iter().map(|(key, _)| key);
        let old: Vec<NoticeKey> = old.filter(|key| is_old(key)).cloned().collect();
        for key in &old {
            self.notices.clear(key);
        }
        if let Some((key, notice)) = notice {
            self.notices.set(key, notice);
        }
    }
}
