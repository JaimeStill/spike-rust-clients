//! A copy of an item's file, opened in another program: its button, and beneath it what is to be known of it.
//!
//! Where a card stands for the file it is beside the download, and otherwise beneath the item's facts. The room for all that is
//! said as it goes well is there from the beginning, so that nothing moves beneath a person's hand. A failure may take more.

use super::item::Far;
use super::session::{Piece, Placed};
use super::{Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::copy::Answer;
use mikoshi_state::focus::InView;
use mikoshi_state::state::Copying;
use native_components::layout::{Align, Part};
use native_components::{Contents, Theme, label_size_within};
use native_surface::{Job, TextAlign};
use native_view::Ui;

pub(super) const OPEN: Id = Id::View(InView::OpenCopy);
pub(super) const COPIED: Id = Id::Region(Region::Copied);

const BEFORE: &str =
    "Opens a copy in another program. Changes there don\u{2019}t come back to Mikoshi.";
const HANDED: &str = "Your system has it now, and may ask which program opens it.";
const OPENED: &str = "Your system took the copy. Changes there don\u{2019}t come back to Mikoshi.";
/// What its button says.
const OPENS: [&str; 3] = ["Open a copy", "Stop opening", "Open again"];

fn fetching(far: String) -> String {
    format!("Fetching a copy: {far}")
}

impl<F: Feed> Screen<F> {
    fn copying(&self) -> Option<&Copying> {
        self.feed.state().copying_of(self.detail()?.item.id)
    }

    /// What its button says in fewer words than its name, which has the item's in it.
    pub(super) fn opens(&self) -> &'static str {
        match self.copying() {
            Some(Copying::Fetching(_) | Copying::Handed) => OPENS[1],
            Some(Copying::Ended(Ok(it))) if it.answer == Answer::Opened => OPENS[2],
            _ => OPENS[0],
        }
    }

    /// What is said beneath its button, and whether that is a trouble.
    pub(super) fn copying_said(&self, far: Far) -> Option<(String, bool)> {
        let item = &self.detail()?.item;
        if !item.may_be_opened() {
            return None;
        }
        let trouble = |why: String| (why, true);
        Some(match self.copying() {
            None | Some(Copying::Stopped) => (BEFORE.to_owned(), false),
            Some(Copying::Fetching(read)) => (fetching(far.said(*read, item.size)), false),
            Some(Copying::Handed) => (HANDED.to_owned(), false),
            Some(Copying::Ended(Err(error))) => {
                trouble(format!("{error} Press Open a copy to try again."))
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
                        "It holds something else than its name says, so it isn\u{2019}t opened."
                            .to_owned(),
                    ),
                    Answer::Failed(why) => {
                        trouble(format!("{why} Press Open a copy to try again."))
                    }
                };
                match it.changed.first() {
                    Some(path) => {
                        let path = path.display();
                        let more = format!("{said} A copy that was changed before is kept: {path}");
                        (more, is_trouble)
                    }
                    None => (said, is_trouble),
                }
            }
        })
    }

    /// The button in a place as wide as the widest of what it says, so that nothing beside it moves.
    pub(super) fn lay_open(&self, wide: f32, align: Align) -> Piece {
        let place = Part::column().align_items(align).width(wide);
        place.with([Part::named(OPEN)])
    }

    /// How wide that place is.
    pub(super) fn open_width(&self, ui: &mut Ui<'_, Id>, theme: &Theme, most: f32) -> f32 {
        let sizes = OPENS.map(|it| label_size_within(ui, theme, it, most).0);
        sizes.into_iter().fold(0.0, f32::max)
    }

    /// The words beneath it, in the room of the highest that may take their place unless something fails.
    pub(super) fn lay_copying(
        &self,
        theme: &Theme,
        (most, align): (f32, TextAlign),
    ) -> Option<Piece> {
        let (said, is_trouble) = self.copying_said(Far::Exact)?;
        let size = self.detail()?.item.size;
        let words = |text: &str, is_trouble: bool| {
            let ink = if is_trouble {
                theme.danger.ink
            } else {
                theme.muted
            };
            let mut job = Job::new(text, theme.small(ink));
            job.align = align;
            Part::words(job).width(most)
        };
        let far = Far::Exact.said(size.saturating_sub(1), size);
        let others = [
            BEFORE.to_owned(),
            fetching(far),
            HANDED.to_owned(),
            OPENED.to_owned(),
        ];
        let others = others.map(|it| words(&it, false).hidden(true));
        let own = words(&said, is_trouble).key(COPIED);
        Some(Part::stack().with([own]).with(others))
    }

    /// Both beneath the item's facts, where no card stands for the file.
    pub(super) fn arrange_copying(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
    ) -> Option<Placed> {
        let is_own = |id: &Id| *id == OPEN || *id == COPIED;
        let page = Contents::of(ui, &Id::Region(Region::Listed)).only(is_own);
        if !page.ids().contains(&OPEN) {
            return None;
        }
        let words = self.lay_copying(theme, (width, TextAlign::default()));
        let wide = self.open_width(ui, theme, width);
        let own = Part::column()
            .gap(theme.focus_reach)
            .align_items(Align::Start)
            .with([self.lay_open(wide, Align::Start)])
            .with(words);
        let measures = &mut self.measures(ui, (width, f32::INFINITY));
        let places = self.laid(own, &page, measures, width);
        let mut placed = Placed::of(&places);
        // What a part has to say is taken in as pieces.
        placed.pieces = std::mem::take(&mut placed.said);
        Some(placed)
    }
}
