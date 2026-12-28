//! The details of an item: what there is to say of it, and what happened to it, each on a tab. They stand beside its content where
//! there is room for both, in a drawer over it where there isn't, and over the whole of a window as narrow as a phone's.
//!
//! Which tab shows and whether they are open is the state's. How much room there is, in letters and not in the window's width, is
//! decided here alone, as a frame begins: so that the page that is declared and the picture that is drawn have the same.

use super::body::Which;
use super::page::Leave;
use super::session::{Piece, Placed};
use super::{Command, Id, PANE, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::name_of;
use mikoshi_domain::items::{IngestState, ItemType, size_in_words};
use mikoshi_domain::signals::duration_text;
use mikoshi_state::command::Command as Asked;
use mikoshi_state::details::{Fit, Tab};
use mikoshi_state::focus::{Focus, InDetails};
use native_components::layout::{Align, Part};
use native_components::{Contents, Scrolled, Theme, said};
use native_surface::{Event, Input, Job, Point, Rect};
use native_view::{Page, Ui, width_inside};

/// How wide they are beside the content, and what they leave the content at least, in em. Beside it they have to be high enough
/// to read too.
const PANEL: f32 = 19.0;
const CONTENT: f32 = 36.0;
const HIGH: f32 = 24.0;
/// How much of the window a drawer takes at the most, and in how narrow a window, in em, they take all of it.
const DRAWER: f32 = 0.88;
const PHONE: f32 = 27.0;
/// How wide the names of the facts are, in em.
const NAMES: f32 = 5.5;

const DETAILS: Id = Id::Region(Region::Details);
const PANEL_OF: Id = Id::Region(Region::Panel);

/// How an item's reading stands, in a word or two.
fn status(ingest: &IngestState) -> &str {
    match ingest {
        IngestState::Pending => "Waiting to be read",
        IngestState::Running => "Being read",
        IngestState::Completed => "Ready",
        IngestState::Failed => "Couldn't be read",
        IngestState::Incomplete => "Read in part",
        IngestState::Cancelled => "Stopped",
        IngestState::Unknown(other) => other.as_str(),
    }
}

impl<F: Feed> Screen<F> {
    /// Tells the state how much room there is for the details, where that has changed.
    pub(super) fn fit_details(&mut self) {
        let em = |wide: f32| wide / self.theme.em(1.0);
        let room = self.wide - self.docked(self.wide) - 2.0 * self.margin();
        let fit = if em(room) >= PANEL + CONTENT && em(self.high) >= HIGH {
            Fit::Beside
        } else if em(self.wide) < PHONE {
            Fit::Whole
        } else {
            Fit::Drawer
        };
        if self.feed.state().details_fit() != fit {
            let _ = self.feed.run(Asked::FitDetails(fit));
        }
    }

    /// How wide they are beside the content, where they are open there.
    pub(super) fn details_beside(&self) -> Option<f32> {
        let state = self.feed.state();
        let is_beside = state.shows_details() && !state.has_details_over();
        is_beside.then(|| self.theme.em(PANEL).round())
    }

    /// Where they lie over the window, where they do.
    fn details_over(&self, window: Rect) -> Option<Rect> {
        let state = self.feed.state();
        state.has_details_over().then(|| {
            if state.details_fit() == Fit::Whole {
                return window;
            }
            let wide = self.theme.em(PANE).min(window.width() * DRAWER).round();
            Rect {
                left: window.right - wide,
                ..window
            }
        })
    }

    /// Closes the drawer once a press on the dimmed ground beside it ends. As it goes down would be too soon: what is under the
    /// pointer would take the rest of the press.
    pub(super) fn press_beside(&mut self, input: &Input) {
        let window = Rect::sized(Point::ZERO, input.size.0, input.size.1);
        let over = self.details_over(window);
        let over = over.filter(|_| self.feed.state().dialog().is_none());
        for event in &input.events {
            match event {
                Event::Down { at, .. } => {
                    self.is_beside = over.is_some_and(|it| !it.contains(*at));
                }
                Event::Up(at) if std::mem::take(&mut self.is_beside) => {
                    if over.is_some_and(|it| !it.contains(*at)) {
                        self.ask(Asked::Close);
                    }
                }
                Event::Lost => self.is_beside = false,
                _ => {}
            }
        }
    }

    /// What there is to say of the item, each by what it is and as a person reads it.
    pub(super) fn facts(&self) -> Vec<(&'static str, String)> {
        let Some((view, detail)) = self.item().zip(self.detail()) else {
            return Vec::new();
        };
        let item = &detail.item;
        // Nearly all are files, which their kind says already.
        let made = match &item.item_type {
            ItemType::File => None,
            ItemType::Record => Some("Record"),
            ItemType::Analysis => Some("Analysis"),
            other => Some(other.as_str()),
        };
        let pages = self.pdf().map(|it| it.sizes().len().to_string());
        let across = match self.preview() {
            Some(Preview::Picture(picture)) => {
                let (wide, high) = picture.size();
                Some(format!("{wide} \u{d7} {high}"))
            }
            _ => None,
        };
        let state = self.feed.state();
        let ingest = view.ingest().unwrap_or_else(|| item.ingest.clone());
        let facts = [
            ("Kind", Some(name_of(&item.media_type))),
            ("Type", made.map(str::to_owned)),
            ("Size", Some(size_in_words(item.size))),
            ("Pages", pages),
            ("Length", item.duration.map(duration_text)),
            ("Picture size", across),
            ("Added", Some(item.created.local(state.zone()).in_words())),
            ("Context", state.path_said()),
            ("Status", Some(status(&ingest).to_owned())),
        ];
        let facts = facts.into_iter();
        facts.filter_map(|(what, it)| Some((what, it?))).collect()
    }

    /// Declares them: over the tabs whose they are, where nothing else says it, and beneath those what the one that shows has.
    pub(super) fn declare_details(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        let is_whole = state.details_fit() == Fit::Whole;
        self.declare_said(page, [(Region::DetailsOf, is_whole)]);
        self.declare_controls(page, controls, leave);
        let tab = state.details_tab();
        page.open(PANEL_OF, self.region(Region::Panel), Vec::new());
        self.here.details[tab as usize].declare(page);
        match tab {
            Tab::Metadata => {
                let facts = 0..self.facts().len();
                self.declare_said(page, facts.map(|at| (Region::Fact(at), true)));
            }
            Tab::Events => self.declare_stages(page),
        }
        page.close();
    }

    /// Shows them where they lie over an item, over the rest of the window, which they dim.
    pub(super) fn show_details_over(&mut self, ui: &mut Ui<'_, Id>, window: Rect) {
        if let Some(place) = self.details_over(window) {
            ui.backend.fill(window, 0.0, self.theme.bg.scrim);
            self.show_details(ui, place, true);
        }
    }

    /// Shows them in this place.
    pub(super) fn show_details(&mut self, ui: &mut Ui<'_, Id>, place: Rect, is_over: bool) {
        let theme = self.theme.clone();
        let (space, reach) = (theme.space, theme.focus_reach);
        ui.place(&DETAILS, place);
        let ground = if is_over {
            theme.bg.raised
        } else {
            theme.bg.base
        };
        ui.backend.fill(place, 0.0, ground);
        let line = Rect {
            right: place.left + theme.width.thin,
            ..place
        };
        ui.backend.fill(line, 0.0, theme.rule);
        // Beside the content they end where that and the bar over it end.
        let edge = if is_over { space.s } else { 0.0 };
        let inside = Rect::new(
            place.left + space.s,
            place.top + edge,
            place.right - edge,
            place.bottom,
        );
        let head = self.arrange_details_head(ui, &theme, inside.width());
        self.show_session(ui, &theme, &head, (inside, inside.top));
        let top = inside.top + head.bottom;
        let rule = Rect::new(place.left, top, place.right, top + theme.width.thin);
        ui.backend.fill(rule, 0.0, theme.rule);

        // The ring around what has the keyboard needs some room.
        let view = Rect::new(
            inside.left - reach,
            rule.bottom,
            place.right,
            place.bottom.max(rule.bottom),
        );
        ui.place(&PANEL_OF, view);
        let width = (width_inside(view.width()) - 2.0 * reach - edge).max(1.0);
        let own = self.arrange_panel(ui, &theme, width);
        let focus = ui.focus().and_then(|id| own.place(id));
        let focus = focus.map(|it| (it.top, it.bottom + 2.0 * space.s));
        let pieces = |each: &mut dyn FnMut(&Id, (f32, f32))| own.each(space.s, each);
        let scrolled = Scrolled::still(own.bottom + 2.0 * space.s, focus, &pieces);
        let which = Which::Details(self.feed.state().details_tab());
        let shown = (&PANEL_OF, view, reach);
        self.show_body(which, ui, &theme, shown, scrolled, |it, ui, top| {
            it.show_session(ui, &theme, &own, (inside, top + space.s));
        });
    }

    /// Finds the place of what stands over the panel: the item's name where they take the whole window, and beneath it the tabs
    /// with what closes them at the end of their row.
    fn arrange_details_head(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Placed {
        let named = Id::Region(Region::DetailsOf);
        let page = Contents::of(ui, &DETAILS);
        let page = page.only(|id| matches!(id, Id::Details(_)) || *id == named);
        let name = page.ids().contains(&named);
        let name = name.then(|| said(ui, &named, theme.title(theme.size.l)));
        let row = Part::row().align_items(Align::Center);
        let row = row.with([
            Part::named(Id::Details(InDetails::Tabs)).align_self(Align::End),
            Part::column().grow(1.0),
            Part::named(Id::Details(InDetails::Close)).shrink(0.0),
        ]);
        let parts = Part::column().gap(theme.space.xs).with(name).with([row]);
        self.settled(ui, &page, parts, width)
    }

    /// Finds the place of what the tab that shows has.
    fn arrange_panel(&self, ui: &mut Ui<'_, Id>, theme: &Theme, width: f32) -> Placed {
        let page = Contents::of(ui, &PANEL_OF);
        if self.feed.state().details_tab() == Tab::Events {
            return self.arrange_stages(ui, theme, width);
        }
        let facts = self.facts().into_iter().enumerate();
        let facts = facts.map(|(at, fact)| lay_fact(theme, at, fact));
        let parts = Part::column().gap(theme.space.xs2).with(facts);
        self.settled(ui, &page, parts, width)
    }

    /// These parts laid out, this wide, as they are shown.
    pub(super) fn settled(
        &self,
        ui: &mut Ui<'_, Id>,
        page: &Contents<Id>,
        parts: Piece,
        width: f32,
    ) -> Placed {
        let measures = &mut self.measures(ui, (width, f32::INFINITY));
        let places = self.laid(parts, page, measures, width);
        let mut placed = Placed::of(&places);
        placed.outlines = self.outlines(&places).collect();
        placed
    }
}

/// A fact on a row: what it is, and beside that what it comes to, in as many lines as it takes.
fn lay_fact(theme: &Theme, at: usize, (what, it): (&'static str, String)) -> Piece {
    let name = Part::words(Job::new(what, theme.small(theme.muted)));
    let it = Part::words(Job::new(it, theme.small(theme.ink)));
    let row = Part::row()
        .gap(theme.space.xs)
        .key(Id::Region(Region::Fact(at)));
    row.with([
        name.width(theme.em(NAMES)).shrink(0.0),
        it.flex_share(1.0).min_width(0.0),
    ])
}
