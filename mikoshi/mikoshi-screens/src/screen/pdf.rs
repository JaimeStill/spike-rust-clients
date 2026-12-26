//! The PDF in an item: its pages under each other, which scroll with the rest of the item as a text does, and the line
//! beneath them that stays: which page is read, and the file itself.
//!
//! The window tells the state which pages show and how wide ([`Screen::see_pages`]), as it tells it how wide it is itself, and
//! the state asks for the page that is wanted next.

use super::controls::number_size;
use super::session::{Piece, Placed};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::pdf::{Pdf, Room, Sight};
use mikoshi_state::command::Command as Asked;
use mikoshi_state::focus::InView;
use native_components::layout::{Align, Part};
use native_components::{
    Contents, Enlarge, Leaf as Shown, LeafRoom, Over, Sheaf, Sheet, Theme, glyph_button_size,
};
use native_interface::{Control, Key, Kind, Modifiers, Press};
use native_surface::{Job, Level, Picture, Rect};
use native_view::{Page, Ui};
use std::time::{Duration, Instant};

/// What a page says that takes long.
const DRAWING: &str = "Drawing\u{2026}";
/// What stands on a page that can't be shown. Why is said on the line beneath, while it is read.
const UNSHOWN: &str = "This page can't be shown.";
/// What is said of a page that may lack letters.
const LACKS: &str = "Letters may be missing from this page: the file names a font for them that it doesn't bring. Another program \
     may show them, once the file is downloaded.";

/// What is said of a file that is damaged, for as long as it shows.
pub(super) const DAMAGED: &str = "This file is damaged or cut off. Pages may be missing.";

/// The key that a command is held with, as a keyboard names it.
const COMMAND: &str = if cfg!(target_os = "macos") {
    "\u{2318}"
} else {
    "Ctrl"
};

/// What a person does with the pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// Types this for the number of the page to go to.
    Write(String),
    /// Goes to the page of the number that was typed.
    Go,
    /// Takes back what was typed.
    PutBack,
    /// Has the pages another size.
    Enlarge(Enlarge),
}

/// What was typed for the number of a page.
#[derive(Debug)]
pub(super) struct Typed {
    text: String,
    /// Whether a person asked to go there, and there is no such page.
    is_refused: bool,
}

/// What a tool is told of the pages, which are pictures to it.
const UNTOLD: &str =
    "The text of a PDF can't be read here. Download the file to read it in another program.";

/// Whether it stands on the line beneath the pages, or over it.
fn is_foot(id: &Id) -> bool {
    matches!(
        id,
        Id::Region(
            Region::Damage | Region::PageNote | Region::Saved | Region::NoPage | Region::PageRead
        ) | Id::PageNumber
            | Id::Larger
            | Id::Smaller
            | Id::View(InView::TryPage | InView::Save)
    )
}

impl<F: Feed> Screen<F> {
    pub(super) fn pdf(&self) -> Option<&Pdf> {
        self.feed.state().pdf()
    }

    /// Tells the state what shows of the PDF, where that has changed since, or its width has settled.
    pub(super) fn see_pages(&mut self, time: f64) {
        let now = self.moment(time);
        let Some(pdf) = self.pdf() else {
            return;
        };
        let sight = self.sight();
        if *pdf.sight() != sight || pdf.settles().is_some_and(|at| at <= now) {
            let _ = self.feed.run(Asked::SeePages(sight, now));
        }
    }

    /// What the last frame showed of the PDF.
    fn sight(&self) -> Sight {
        let leaves = &self.here.leaves;
        Sight {
            seen: leaves.shown(),
            read: leaves.read(),
            room: room(leaves.room()),
        }
    }

    /// The moment that a frame is at, by the window's own clock.
    fn moment(&self, time: f64) -> Instant {
        self.began + Duration::try_from_secs_f64(time).unwrap_or_default()
    }

    /// Which page this is, of how many.
    fn page_said(&self, page: Option<usize>) -> String {
        let all = self.pdf().map_or(0, |it| it.sizes().len());
        match page {
            Some(page) => format!("Page {} of {all}", page + 1),
            None if all == 1 => "1 page".to_owned(),
            None => format!("{all} pages"),
        }
    }

    /// The same as a tool is told it, once a person stays at one.
    pub(super) fn page_told(&self) -> String {
        let read = self.page_said(self.here.leaves.rests_at());
        let size = (self.here.leaves.rests_size() * 100.0).round() / 100.0;
        if size == 1.0 {
            read
        } else {
            format!("{read}, {size} times as large as it fits")
        }
    }

    /// What a tool is told of all the pages: what they are, and that it can't read them.
    pub(super) fn pages_told(&self) -> (String, &'static str) {
        let all = self.page_said(None);
        (format!("PDF, {all}"), UNTOLD)
    }

    /// What there is to say of the page that is read, and whether it is a trouble.
    pub(super) fn page_note(&self) -> Option<(String, bool)> {
        let (pdf, page) = (self.pdf()?, self.here.leaves.read()?);
        if let Some(why) = pdf.failed(page) {
            return Some((format!("Page {} can't be shown. {why}", page + 1), true));
        }
        let drawn = pdf.drawn(page)?;
        drawn.lacks_letters().then(|| (LACKS.to_owned(), false))
    }

    /// Why the program that draws the page that is read failed, for who looks closer.
    pub(super) fn page_why(&self) -> Option<String> {
        let (pdf, page) = (self.pdf()?, self.here.leaves.read()?);
        pdf.failed(page)?.technical().map(why)
    }

    /// Declares the pages, as one: there is nothing in them to use.
    pub(super) fn declare_pages(&self, page: &mut Page<'_, Id, Command>) {
        if self.pdf().is_some() {
            self.here.leaves.declare(page, self.region(Region::Pages));
        }
    }

    /// Declares what is said beneath them, before what there is to do there.
    pub(super) fn declare_page_read(&self, page: &mut Page<'_, Id, Command>) {
        let has_pages = self.pdf().is_some();
        let said = [
            (Region::Damage, self.pdf().is_some_and(Pdf::is_damaged)),
            (Region::PageNote, has_pages && self.page_note().is_some()),
            (Region::Saved, has_pages && self.saving_said().is_some()),
            (Region::NoPage, self.no_page().is_some()),
        ];
        self.declare_said(page, said);
        if self.has_page_number() {
            let submit = Command::Pages(Leaf::Go);
            let own = Control {
                about: self.no_page(),
                is_invalid: self.no_page().is_some(),
                ..Control::new("Page number", Kind::Field { submit })
            };
            // Else Escape does what it does anywhere on the page.
            let typed = self.here.typed.as_ref();
            let back = typed.map(|_| (Key::Escape.into(), Command::Pages(Leaf::PutBack)));
            page.open(Id::PageNumber, own, back.into_iter().collect());
            page.close();
        }
        self.declare_said(page, [(Region::PageRead, has_pages)]);
        if has_pages {
            self.declare_sizes(page);
        }
    }

    /// Declares what makes the pages larger and smaller: a button each, and the keys that a browser has for it.
    fn declare_sizes(&self, page: &mut Page<'_, Id, Command>) {
        let command = |to| Command::Pages(Leaf::Enlarge(to));
        for (id, to, name, sign, end) in [
            (
                Id::Smaller,
                Enlarge::Smaller,
                "Show the pages smaller",
                "\u{2212}",
                "They fit as they are.",
            ),
            (
                Id::Larger,
                Enlarge::Larger,
                "Show the pages larger",
                "+",
                "They can't be shown larger.",
            ),
        ] {
            let can = self.here.leaves.can(to);
            let own = Control {
                refused: (!can).then(|| end.to_owned()),
                about: can.then(|| format!("{COMMAND}+{sign}")),
                ..Control::button(name, command(to))
            };
            page.add(id, own);
        }
        for (typed, to) in [
            ('+', Enlarge::Larger),
            // The same key without Shift, where they share one.
            ('=', Enlarge::Larger),
            ('-', Enlarge::Smaller),
            ('0', Enlarge::Fit),
        ] {
            for shift in [false, true] {
                let press = Press {
                    modifiers: Modifiers {
                        shift,
                        control: true,
                        ..Modifiers::NONE
                    },
                    repeated: true,
                    ..Key::Char(typed).into()
                };
                page.hear(press, command(to));
            }
        }
    }

    /// Whether there is another page to go to.
    fn has_page_number(&self) -> bool {
        self.pdf().is_some_and(|it| it.sizes().len() > 1)
    }

    /// What the field for the page's number has in it: what was typed, or the page that is read, or the nearest to that.
    pub(super) fn page_number(&self) -> String {
        // While only the details show it is the first, which is what comes next.
        let read = || self.here.leaves.nearest().map(|it| (it + 1).to_string());
        let typed = self.here.typed.as_ref().map(|it| it.text.clone());
        typed.or_else(read).unwrap_or_default()
    }

    /// What is said of a number that is no page's, once a person has asked to go there.
    pub(super) fn no_page(&self) -> Option<String> {
        self.here.typed.as_ref().filter(|it| it.is_refused)?;
        let all = self.pdf()?.sizes().len();
        Some(format!(
            "There is no such page. Type a number from 1 to {all}."
        ))
    }

    /// Does what a person asks of the pages.
    pub(super) fn leaf(&mut self, leaf: Leaf) {
        match leaf {
            Leaf::Write(text) => {
                self.here.typed = Some(Typed {
                    text,
                    is_refused: false,
                });
            }
            Leaf::PutBack => self.here.typed = None,
            Leaf::Enlarge(to) => self.here.leaves.enlarge(to),
            Leaf::Go => {
                let Some(typed) = &mut self.here.typed else {
                    return;
                };
                let all = self.feed.state().pdf().map_or(0, |it| it.sizes().len());
                let page = typed.text.trim().parse::<usize>().ok();
                match page.filter(|it| (1..=all).contains(it)) {
                    Some(page) => {
                        self.here.typed = None;
                        self.here.leaves.go_to(page - 1);
                    }
                    None => typed.is_refused = true,
                }
            }
        }
    }

    /// Goes to the page that was typed, as the field is left. What is none is taken back: the person is elsewhere by then.
    pub(super) fn leave_page_number(&mut self) {
        self.leaf(Leaf::Go);
        self.here.typed = None;
    }

    /// Finds the place of the line beneath the pages, and of what is said over it, so that the buttons stay where they are
    /// as that comes and goes.
    pub(super) fn arrange_page_read(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
    ) -> Placed {
        let page = Contents::of(ui, &Id::Region(Region::View)).only(is_foot);
        let has = |id: &Id| page.ids().contains(id);
        let words = |region, said: &str, is_trouble: bool| -> Option<Piece> {
            let id = Id::Region(region);
            let ink = if is_trouble {
                theme.danger.ink
            } else {
                theme.muted
            };
            let words = Part::words(Job::new(said, theme.small(ink)));
            has(&id).then(|| words.key(id).align_self(Align::Start))
        };
        let damage = words(Region::Damage, DAMAGED, true);
        let note = self
            .page_note()
            .and_then(|(said, is_trouble)| words(Region::PageNote, &said, is_trouble));
        let saved = self
            .saving_said()
            .and_then(|(said, has_failed)| words(Region::Saved, &said, has_failed));
        let no_page = self
            .no_page()
            .and_then(|said| words(Region::NoPage, &said, true));
        let plain = |said: &str| Part::words(Job::new(said, theme.reading(theme.ink)));
        let told = Id::Region(Region::PageRead);
        let read = if self.has_page_number() {
            let all = self.pdf().map_or(0, |it| it.sizes().len());
            // As wide for each page as for the last, so that nothing beside it moves.
            let size = number_size(ui, theme, &all.to_string());
            let number = Part::sized(Id::PageNumber, size).shrink(0.0);
            let row = Part::row().gap(theme.space.xs3).align_items(Align::Center);
            row.with([plain("Page"), number, plain(&format!("of {all}")).key(told)])
        } else {
            plain(&self.page_said(self.here.leaves.read())).key(told)
        };
        let glyph = glyph_button_size(ui, theme, None);
        let sizes = [Id::Smaller, Id::Larger].map(|id| Part::sized(id, glyph).shrink(0.0));
        let sizes = Part::row().gap(theme.space.xs3).with(sizes);
        let does = [InView::TryPage, InView::Save].map(Id::View);
        let does = does.into_iter().filter(|id| has(id));
        let does = does.map(|id| Part::named(id).shrink(0.0));
        let gap = theme.space.xs2;
        let does = Part::row().gap(gap).justify_end().grow(1.0).with(does);
        let line = Part::row().wrap().gap(gap).align_items(Align::Center);
        let around = theme.focus_reach;
        let foot = Part::column()
            .padding(around, theme.space.xs2)
            .gap(theme.space.xs3)
            .with(damage)
            .with(note)
            .with(saved)
            .with(no_page)
            .with([line.with([read, sizes, does])]);
        let mut measures = self.measures(ui, (width, f32::INFINITY));
        Placed::of(&self.laid(foot, &page, &mut measures, width))
    }

    /// Shows the pages, with the rest of the item over them and under them.
    pub(super) fn show_pages(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (view, room, foot): (Rect, f32, Option<Rect>),
        [over, under]: &[Placed; 2],
    ) {
        let listed = Id::Region(Region::Listed);
        ui.place(&listed, view);
        let leaves = &self.here.leaves;
        let (whole, span) = (leaves.whole().clone(), leaves.span());
        let parts = ([over, under], view.height());
        let sheet: Sheet = super::session::sheet(theme, ui.focus(), (&whole, span), parts);
        let pieces = |each: &mut dyn FnMut(&Id, (f32, f32))| over.each(0.0, each);
        let state = self.feed.state();
        let leaf = |index| {
            let pdf = state.pdf();
            if pdf.is_some_and(|it| it.failed(index).is_some()) {
                return Shown::Words(UNSHOWN);
            }
            pdf.and_then(|it| picture(it, index))
                .map_or(Shown::Awaited(DRAWING), Shown::Picture)
        };
        let sheaf = Sheaf {
            room,
            foot,
            leaf: &leaf,
            sheet,
            over: Over {
                region: &listed,
                height: over.bottom,
                pieces: &pieces,
            },
        };
        let (top, bottom) = self.here.leaves.show(ui, theme, view, &sheaf);
        if self.here.leaves.is_scrolled() {
            // They go on from where they went by themselves, which the number says then.
            self.here.typed = None;
        }
        ui.within(view, |ui| {
            self.show_session(ui, theme, over, (view, top - over.bottom));
            self.show_session(ui, theme, under, (view, bottom));
        });
        self.await_pages(ui);
    }

    /// Has the next frame come in which the state is told what shows, or the width has settled.
    fn await_pages(&self, ui: &mut Ui<'_, Id>) {
        let now = self.moment(ui.time());
        let Some(pdf) = self.pdf() else {
            return;
        };
        if *pdf.sight() != self.sight() {
            ui.backend.wake();
        } else if let Some(at) = pdf.settles() {
            ui.backend.wake_after(at.saturating_duration_since(now));
        }
    }
}

/// The room for a page, as what draws it takes it.
pub(super) fn room(room: LeafRoom) -> Room {
    let LeafRoom { wide, scale, size } = room;
    Room { wide, scale, size }
}

/// What the technical words of an error are told as.
pub(super) fn why(technical: &str) -> String {
    format!("Why: {technical}")
}

/// A page as it was drawn last, as the toolkit takes it.
fn picture(pdf: &Pdf, index: usize) -> Option<Picture> {
    let drawn = pdf.drawn(index)?;
    let level = Level {
        size: drawn.size(),
        pixels: drawn.pixels().clone(),
    };
    Picture::new(drawn.size(), [level])
}
