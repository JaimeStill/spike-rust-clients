//! A copy of an item's file, opened in another program: what is said of it beneath the bar that its button stands in.

use super::item::Far;
use super::session::Piece;
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::copy::Answer;
use mikoshi_state::state::{Copying, Opens};
use native_components::Theme;
use native_components::layout::Part;
use native_surface::Job;

pub(super) const COPIED: Id = Id::Region(Region::Copied);

const HANDED: &str = "Your system has it now, and may ask which program opens it.";
const OPENED: &str = "Your system took the copy. Changes there don't come back to Mikoshi.";
/// Where another try may go well.
const AGAIN: &str = " Press Open a copy to try again.";
fn fetching(far: String) -> String {
    format!("Fetching a copy: {far}")
}

impl<F: Feed> Screen<F> {
    fn copying(&self) -> Option<&Copying> {
        self.feed.state().copying_of(self.detail()?.item.id)
    }

    /// What its button does now.
    pub(super) fn opens(&self) -> Option<Opens> {
        Some(self.feed.state().opens(self.detail()?.item.id))
    }

    /// What is said beneath the bar, and whether that is a trouble. Nothing before it is opened: its button's hint says then
    /// what there is to know.
    pub(super) fn copying_said(&self, far: Far) -> Option<(String, bool)> {
        let item = &self.detail()?.item;
        if !self.feed.state().may_be_opened(item) {
            return None;
        }
        let trouble = |why: String| (why, true);
        Some(match self.copying() {
            None | Some(Copying::Stopped) => return None,
            Some(Copying::Fetching(read)) => (fetching(far.said(*read, item.size)), false),
            Some(Copying::Handed) => (HANDED.to_owned(), false),
            Some(Copying::Ended(Err(error))) => {
                let again = if error.is_transient() { AGAIN } else { "" };
                trouble(format!("{error}{again}"))
            }
            Some(Copying::Ended(Ok(it))) => {
                let (said, is_trouble) = match &it.answer {
                    Answer::Opened => (OPENED.to_owned(), false),
                    // On Linux that is also the answer where there is no program for it.
                    Answer::Dismissed => (
                        "No program was opened. Download it to open it yourself.".to_owned(),
                        false,
                    ),
                    Answer::NoProgram => trouble(
                        "No program here opens it. Download it to open it yourself.".to_owned(),
                    ),
                    Answer::Refused => trouble(
                        "It holds something else than its name says, so it isn't opened."
                            .to_owned(),
                    ),
                    Answer::Macro => trouble("It holds a macro, so it isn't opened.".to_owned()),
                    Answer::Unable(why) => trouble(why.clone()),
                    Answer::Failed(why) => trouble(format!("{why}{AGAIN}")),
                };
                let said = match it.kept() {
                    Some(kept) => format!("{said} {kept}"),
                    None => said,
                };
                (said, is_trouble)
            }
        })
    }

    /// The words beneath the bar of what can be done with the item.
    pub(super) fn lay_copying(&self, theme: &Theme) -> Option<Piece> {
        let (said, is_trouble) = self.copying_said(Far::Exact)?;
        let ink = if is_trouble {
            theme.danger.ink
        } else {
            theme.muted
        };
        Some(Part::words(Job::new(said, theme.small(ink))).key(COPIED))
    }
}
