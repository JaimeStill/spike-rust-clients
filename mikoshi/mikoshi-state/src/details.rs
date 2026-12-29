//! The details of an item, beside its content or over it: whether they show, and which tab of them.
//!
//! Beside the content they stay as a person left them from one item to the next. Over it they are closed first, take the
//! keyboard as a dialog does, and close as the item is left. Which of the two there is room for the UI tells.

/// How much room there is for the details of an item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Fit {
    /// Beside the content.
    #[default]
    Beside,
    /// In a drawer over a part of the window.
    Drawer,
    /// Over all of it: on a phone a drawer would leave a strip of the content that is of no use.
    Whole,
}

/// One tab of the details.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    /// What there is to say of the item.
    #[default]
    Metadata,
    /// What happened to it.
    Events,
}

impl Tab {
    /// Each of them, in their order.
    pub const ALL: [Self; 2] = [Self::Metadata, Self::Events];

    /// What it is called.
    pub fn name(self) -> &'static str {
        match self {
            Self::Metadata => "Metadata",
            Self::Events => "Events",
        }
    }
}

/// How they stand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Details {
    fit: Fit,
    /// Whether a person has them open beside the content. It is kept while there is no room for that.
    stays: bool,
    /// Whether they are open over it.
    is_over: bool,
    /// The tab that shows.
    pub(crate) tab: Tab,
}

impl Details {
    pub(crate) fn fit(&self) -> Fit {
        self.fit
    }

    /// Whether they are open.
    pub(crate) fn is_open(&self) -> bool {
        match self.fit {
            Fit::Beside => self.stays,
            Fit::Drawer | Fit::Whole => self.is_over,
        }
    }

    pub(crate) fn toggle(&mut self) {
        match self.fit {
            Fit::Beside => self.stays = !self.stays,
            Fit::Drawer | Fit::Whole => self.is_over = !self.is_over,
        }
    }

    /// Takes in how much room there is. What was open over the content stays open beside it. What was open beside it isn't put over
    /// it, which nobody asked for, and is there again as there is room.
    pub(crate) fn take_room(&mut self, fit: Fit) {
        self.fit = fit;
        if fit == Fit::Beside {
            self.stays |= std::mem::take(&mut self.is_over);
        }
    }

    /// Closes them where they are over the content, and says whether they were.
    pub(crate) fn close_over(&mut self) -> bool {
        std::mem::take(&mut self.is_over)
    }
}

#[cfg(test)]
mod tests {
    use super::{Details, Fit};

    /// Beside the content they stay open, over it they are opened anew each time, and the one says nothing of the other.
    #[test]
    fn they_stay_open_beside_the_content_and_never_come_over_it_by_themselves() {
        let mut details = Details::default();
        assert!(!details.is_open(), "closed until a person asks");
        details.toggle();
        assert!(details.is_open());
        assert!(!details.close_over(), "nothing lies over the content");
        for fit in [Fit::Drawer, Fit::Whole] {
            details.take_room(fit);
            assert!(!details.is_open(), "{fit:?}: nobody asked for it there");
            details.toggle();
            assert!(details.is_open());
            assert!(details.close_over() && !details.is_open(), "{fit:?}");
        }
        details.toggle();
        details.take_room(Fit::Drawer);
        assert!(details.is_open(), "over a part of it as over all");
        details.take_room(Fit::Beside);
        assert!(details.is_open(), "as it was left there");
        details.toggle();
        details.take_room(Fit::Drawer);
        assert!(!details.is_open());
        details.toggle();
        details.take_room(Fit::Beside);
        assert!(details.is_open(), "what was asked for over it stays");
    }
}
