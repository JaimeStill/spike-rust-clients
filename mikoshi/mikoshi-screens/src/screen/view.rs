//! The main view: what holds atop it, and its controls. One with a conversation is in
//! `session`, and a context's lists are in `sessions` and `items`.

use super::actions::is_action;
use super::body::Which;
use super::decisions::is_decision;
use super::names::is_below;
use super::page::Leave;
use super::session::{Placed, is_tab};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::view::View;
use native_components::layout::{Align, Part};
use native_components::{Scrolled, Theme, flow, link_size, ring};
use native_surface::{Color, Job, Laid, Point, Rect};
use native_view::{Page, Ui, width_inside};
use std::rc::Rc;

/// The button that takes a rename or a move back.
const UNDO: Id = Id::View(InView::Undo);

/// What holds atop the main view, laid out.
pub(super) struct Banner {
    region: Region,
    /// The colors of its ground and of its mark.
    scale: (Color, Color),
    /// What it says, and why.
    words: Vec<Rc<Laid>>,
    /// How large its button is, at its right.
    button: Option<(f32, f32)>,
    /// With the gap under it.
    height: f32,
}

impl Banner {
    pub(super) fn is_of(&self, region: Region) -> bool {
        self.region == region
    }

    /// Its place in a layout this wide, with its button's, `edge` from its own edges. Whoever shows it shows both.
    pub(super) fn part(&self, width: f32, edge: f32) -> Part<Id> {
        let id = Id::Region(self.region);
        let Some(button) = self.button else {
            return Part::sized(id, (width, self.height));
        };
        let button = Part::sized(UNDO, button);
        let row = Part::row().justify_end().align_items(Align::Start);
        let row = row.padding(edge, edge).width(width).height(self.height);
        row.key(id).with([button])
    }
}

/// Says each banner, with its edges, the first `top` from the top.
pub(super) fn each_banner(banners: &[Banner], mut top: f32, each: &mut dyn FnMut(&Id, (f32, f32))) {
    for banner in banners {
        let place = (top, top + banner.height);
        each(&Id::Region(banner.region), place);
        if banner.button.is_some() {
            each(&UNDO, place);
        }
        top += banner.height;
    }
}

/// The place of the banner that has the focus, `reach` beneath the top of what it scrolls with.
pub(super) fn focused_banner(
    ui: &Ui<'_, Id>,
    banners: &[Banner],
    reach: f32,
) -> Option<(f32, f32)> {
    let mut found = None;
    each_banner(banners, reach, &mut |id, (top, bottom)| {
        if ui.focus() == Some(id) {
            found = Some((top - reach, bottom + reach));
        }
    });
    found
}

impl<F: Feed> Screen<F> {
    /// Declares what is in the main view: what holds atop it, its heading, whose it is, and what each view says is in it.
    pub(super) fn declare_view<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        self.here.scrolled.declare(page);
        self.declare_said(
            page,
            [
                (Region::Unreachable, state.unreachable().is_some()),
                (Region::ReadOnly, state.is_read_only()),
                (Region::Altered, state.altered().is_some()),
            ],
        );
        let (top, rest) = self.before(controls, |id| {
            !matches!(id, Id::View(InView::Undo | InView::Top))
        });
        // What scrolls with a list is in the list's region, or the keys that scroll would turn nothing from there.
        let one = self.one_region();
        let (undo, top) = self.before(top, |id| one.is_some() && *id == Id::View(InView::Top));
        self.declare_controls(page, undo, leave);
        if let Some(region) = one {
            page.open(Id::Region(region), self.region(region), Vec::new());
            self.here.items.declare_around(page);
        }
        self.declare_controls(page, top, leave);
        let is_in_a_context = !matches!(
            state.view(),
            View::Chats | View::Signals(_) | View::Unknown(_)
        );
        // An item says it where its own region begins, with what scrolls there.
        let is_item = matches!(state.view(), View::Item(_));
        let is_of_item = is_item && self.here.head.scrolls;
        self.declare_said(
            page,
            [
                (Region::Empty, self.is_nowhere()),
                (
                    Region::Path,
                    is_in_a_context && !is_of_item && self.has_path_over(),
                ),
            ],
        );
        match state.view() {
            View::Chats => self.declare_chats(page, rest, (false, leave)),
            View::Session(_) => self.declare_session(page, rest, leave),
            View::Sessions(_) => self.declare_sessions(page, rest, leave),
            View::Context(_) | View::Search(_) => self.declare_entries(page, rest, leave),
            View::Item(_) => self.declare_item(page, rest, leave),
            View::Signals(_) => self.declare_signals(page, rest, leave),
            View::Unknown(_) => self.declare_controls(page, rest, leave),
        }
        if one.is_some() {
            page.close();
        }
    }

    /// Declares a context's items or a search's matches, with what is said of them over them, and what turns the pages
    /// under them.
    fn declare_entries<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let is_entry = |id: &Id| matches!(id, Id::View(InView::Item(_) | InView::Match(..)));
        let is_paging = |id: &Id| *id == Id::View(InView::PageSize);
        let is_again = |id: &Id| *id == Id::View(InView::Reload);
        let (tools, rest) =
            self.before(controls, |id| is_again(id) || is_entry(id) || is_paging(id));
        let (again, rest) = self.before(rest, |id| !is_again(id));
        // The rows declare the entries themselves, those too that can't be read, which are no controls of the state's.
        let (_, paging) = self.before(rest, |id| !is_entry(id));
        let said = [
            (Region::Summary, self.filters_applied() > 0),
            (Region::Lexical, self.lexical_only().is_some()),
            (Region::Standing, !self.standing().is_empty()),
            (Region::Unlisted, self.unlisted().is_some()),
        ];
        let (tabs, tools) = self.before(tools, |id| !is_tab(id));
        self.declare_controls(page, tabs, leave);
        let (actions, tools) = self.before(tools, |id| !is_action(id));
        self.declare_actions(page, actions, leave);
        // How it stands comes first, as it is drawn: before what narrows a search, and before what turns the pages too, where
        // there is nothing that can be opened.
        let (by, stands) = said.split_at(2);
        self.declare_said(page, stands.iter().copied());
        self.declare_controls(page, tools, leave);
        self.declare_said(page, by.iter().copied());
        self.declare_controls(page, again, leave);
        if self.has_search() {
            self.declare_matches(page);
        } else {
            self.declare_items(page);
        }
        self.declare_controls(page, paging, leave);
    }

    /// How far what is in the view keeps off its left and its right.
    pub(super) fn margin(&self) -> f32 {
        let space = self.theme.space;
        if self.feed.state().is_wide() {
            space.s
        } else {
            space.xs
        }
    }

    /// Where what is in the view stands, off its edges.
    pub(super) fn inside_view(&self, view: Rect) -> Rect {
        view.inset(self.margin(), self.theme.space.xs)
    }

    pub(super) fn view(&mut self, ui: &mut Ui<'_, Id>, view: Rect) {
        let space = self.theme.space;
        let mut inside = self.inside_view(view);
        if self.feed.state().signals().is_some() {
            let width = width_inside(view.width()) - 2.0 * space.s;
            let banners = self.lay_banners(ui, width);
            self.signals(ui, view, &banners);
            return;
        }
        let banners = self.lay_banners(ui, inside.width());
        let high = banners.iter().map(|it| it.height).sum::<f32>();
        // Where they would take more than half of the room, they scroll away with what they stand over.
        let over = if high > inside.height() / 2.0 {
            high
        } else {
            0.0
        };
        if over == 0.0 {
            self.show_banners(ui, &banners, (inside, inside));
            inside.top += high;
        }
        let is_chat = self.has_conversation()
            || self.has_list()
            || self.is_nowhere()
            || self.item().is_some();
        let tools = self.ids(|id| {
            matches!(id, Id::View(_)) && *id != UNDO && {
                let is_elsewhere = is_chat && (is_below(id) || is_decision(id));
                !is_elsewhere && !is_action(id)
            }
        });
        if is_chat {
            self.session(ui, (view, inside), tools, (&banners, over));
        } else {
            self.scroll_view(ui, view, inside, &tools, (&banners, over));
        }
    }

    /// Shows a view with no conversation: its controls, why its Try again is there, and how it stands, in a region that
    /// scrolls as one where they are taller than the window, as a list's are at 390 px or at the largest text. The
    /// focus going to one brings it into view.
    fn scroll_view(
        &mut self,
        ui: &mut Ui<'_, Id>,
        view: Rect,
        inside: Rect,
        tools: &[Id],
        (banners, over): (&[Banner], f32),
    ) {
        let theme = self.theme.clone();
        // The ring around what has the keyboard needs some room.
        let reach = 6.0;
        let gap = theme.space.xs2;
        let width = inside.width();
        let sizes: Vec<_> = tools.iter().map(|id| self.size(ui, id, width)).collect();
        let (places, mut end) = flow(Rect::new(0.0, 0.0, width, 0.0), (gap, gap), sizes);
        let mut said = Vec::new();
        // Why the view's Try again is there, under the tools, as wide as the view.
        let has_again = ui.control(&Id::View(InView::Reload)).is_some();
        let why = self.feed.state().path().error().filter(|_| has_again);
        if let Some(why) = why.map(ToString::to_string) {
            let mut job = Job::new(why, theme.words(theme.danger.ink));
            job.width = width;
            let words = ui.backend.lay(job);
            said.push((0.0, end + 10.0, words.height, words));
            end += 10.0 + said[0].2;
        }
        let shown = Rect {
            top: inside.top - reach,
            ..view
        };
        let height = over + end + 2.0 * reach;
        let focus = tools.iter().position(|id| ui.focus() == Some(id));
        let focus = focus.map(|index| {
            (
                over + places[index].top,
                over + places[index].bottom + 2.0 * reach,
            )
        });
        let focus = focus.or_else(|| focused_banner(ui, banners, reach));
        let main = Id::Region(Region::View);
        ui.place(&main, shown);
        let left = inside.left;
        let pieces = |each: &mut dyn FnMut(&Id, (f32, f32))| {
            each_banner(banners, reach, each);
            let down = over + reach;
            let all = tools.iter().zip(&places);
            all.for_each(|(id, it)| each(id, (down + it.top, down + it.bottom)));
        };
        let scrolled = Scrolled::still(height, focus, &pieces);
        let place = (&main, shown, theme.focus_reach);
        self.show_body(Which::View, ui, &theme, place, scrolled, |it, ui, top| {
            let top = top + reach;
            if over > 0.0 {
                it.show_banners(ui, banners, (Rect { top, ..inside }, shown));
            }
            let top = top + over;
            for (id, place) in tools.iter().zip(&places) {
                it.put(ui, id, place.moved(left, top));
            }
            for (from, below, _, words) in &said {
                ui.backend
                    .text(Point::new(left + from, top + below), words, None);
            }
        });
    }

    /// Finds the place of what is said where nothing lives at the address, and of the way out.
    pub(super) fn arrange_nowhere(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        width: f32,
        tools: Vec<Id>,
    ) -> Placed {
        let mut placed = Placed::default();
        let (reach, space) = (theme.focus_reach, theme.space);
        let mut top = space.m;
        for id in tools {
            let name = ui.control(&id).map_or("", |it| it.name.as_str());
            if id != Id::View(InView::Top) {
                let (wide, high) = link_size(ui, theme, &id, width - 2.0 * reach);
                let place = Rect::sized(Point::new(reach, top), wide, high);
                top = place.bottom + space.s;
                placed.links.push((id, place));
                continue;
            }
            let mut job = Job::new(name, theme.title(theme.size.xl2));
            job.width = width;
            let words = ui.backend.lay(job);
            let place = Rect::sized(Point::new(0.0, top), words.width.ceil(), words.height);
            placed.said.push((place.corner(), words));
            placed.controls.push((id, place));
            top = place.bottom + space.xs2;
            if let Some(why) = ui.control(&Id::Region(Region::Empty)) {
                let mut job = Job::new(&*why.name, theme.reading(theme.ink));
                job.width = width - 2.0 * reach;
                let words = ui.backend.lay(job);
                let bottom = top + words.height;
                placed.says(ui, Region::Empty, Point::new(reach, top), words);
                top = bottom + space.s;
            }
        }
        placed.bottom = top;
        placed
    }

    /// Lays out what holds atop the main view, each across it.
    fn lay_banners(&self, ui: &mut Ui<'_, Id>, width: f32) -> Vec<Banner> {
        let theme = &self.theme;
        let (edge, gap) = (theme.space.xs, theme.space.xs2);
        let mut banners = Vec::new();
        for (region, scale) in [
            (Region::Unreachable, theme.warning),
            (Region::ReadOnly, theme.accent),
            (Region::Altered, theme.accent),
        ] {
            let Some(control) = ui.control(&Id::Region(region)) else {
                continue;
            };
            let whole = width - 2.0 * edge - theme.width.thick;
            let button = (region == Region::Altered).then(|| self.size(ui, &UNDO, whole));
            let inner = whole - button.map_or(0.0, |it| it.0 + edge);
            let mut job = Job::new(&*control.name, theme.words(theme.ink));
            job.width = inner;
            let mut words = vec![ui.backend.lay(job)];
            if let Some(about) = &control.about {
                let mut job = Job::new(about, theme.notes());
                job.width = inner;
                words.push(ui.backend.lay(job));
            }
            let own: f32 = words.iter().map(|it| it.height).sum();
            let between = theme.space.xs3 * (words.len() - 1) as f32;
            let mut own = own + between;
            if let Some((_, high)) = button {
                // As high as whatever it may come to say, so that nothing under it moves as it says another.
                own = own.max(high);
                for said in self.feed.state().altered_may_say() {
                    let mut job = Job::new(&*said, theme.words(theme.ink));
                    job.width = inner;
                    own = own.max(ui.backend.lay(job).height);
                }
            }
            banners.push(Banner {
                region,
                scale: (scale.tint, scale.stroke),
                words,
                button,
                height: own + 2.0 * edge + gap,
            });
        }
        banners
    }

    /// Shows them across `inside`, from its top down, as far as the `view` shows them.
    pub(super) fn show_banners<'b>(
        &self,
        ui: &mut Ui<'_, Id>,
        banners: impl IntoIterator<Item = &'b Banner>,
        (inside, view): (Rect, Rect),
    ) {
        let mut top = inside.top;
        let theme = &self.theme;
        let (edge, gap) = (theme.space.xs, theme.space.xs2);
        for banner in banners {
            let bottom = top + banner.height - gap;
            let rect = Rect::new(inside.left, top, inside.right, bottom);
            ui.place(&Id::Region(banner.region), rect);
            if banner.region == Region::Altered {
                // Half of it, or of the view where that is lower.
                let least = rect.height().min(view.height()) / 2.0;
                let is_seen = rect.cut(&view).height() >= least;
                let edition = self.feed.state().altered_edition();
                self.altered_seen.set(edition.filter(|_| is_seen));
            }
            ui.backend.fill(rect, theme.radius.s, banner.scale.0);
            let mark = Rect {
                right: rect.left + theme.width.thick,
                ..rect
            };
            ui.backend.fill(mark, 0.0, banner.scale.1);
            if ui.is_marked(&Id::Region(banner.region)) {
                ring(ui, theme, rect);
            }
            let mut at = Point::new(mark.right + edge, rect.top + edge);
            if let Some((wide, high)) = banner.button {
                let corner = Point::new(rect.right - edge - wide, at.y);
                self.put(ui, &UNDO, Rect::sized(corner, wide, high));
                // Its first line is in the middle of the button's.
                let line = self.theme.words(theme.ink).line;
                at.y += ((high - line) / 2.0).max(0.0).round();
            }
            for words in &banner.words {
                ui.backend.text(at, words, None);
                at.y += words.height + theme.space.xs3;
            }
            top += banner.height;
        }
    }
}
