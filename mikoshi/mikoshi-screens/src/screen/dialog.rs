//! The open dialog: its frame, which is the web client's for each of them, and what stands in it.
//!
//! A header row holds the title and Close; the body scrolls between it and the button that goes ahead. What the body
//! holds is laid out once a frame, from its top at zero ([`Inside`]), and shown where it has scrolled to.

use super::body::{BODY, Which};
use super::filter::is_in_filter;
use super::help::{NOTE, table};
use super::page::Leave;
use super::page::place_of;
use super::rules;
use super::{Command, DIALOG, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::command::Field;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{CitedPlace, Focus, InDialog};
use native_components::{
    Body, Row, RowLaid, Scrolled, Table, TableLaid, Theme, chosen_place, flow, glyph, glyph_button,
    glyph_button_size, link, link_size, preview, preview_height, progress, ring, row_line,
};
use native_surface::{Job, Laid, Point, Rect, Style};
use native_view::{Page, Ui};
use std::rc::Rc;

/// How wide the body is at least, in em, for the settings' preview to stand beside their rows.
const BESIDE: f32 = 34.0;
/// How much of that width the rows take, as the web client's do.
const ROWS: f32 = 0.382;
/// How wide the ring before a citation's place is, in em.
const RING: f32 = 0.35;
/// How much room what is chosen needs beside the button that goes ahead, in em. Where there is less it stands over it.
const CHOSEN: f32 = 16.0;
/// How much of the body shows at least, in em, before what is said by the button goes to the body's end.
const ROOM: f32 = 6.0;
/// What Escape is called on a keyboard, beside Close.
const ESCAPE: &str = "Esc";

/// Something in a dialog's body that isn't a control.
pub(super) enum Part {
    /// Words, which an accessibility tool is told as this region.
    Words(Region, Rc<Laid>),
    /// A row of a list, which stands for this, and the region that a tool is told its quiet line as, where that is another.
    Row(Id, RowLaid, Option<Region>),
    /// The line that ends a row, and what stands beneath it of the same thing.
    RowEnd,
    /// Words that a control says already.
    Said(Rc<Laid>),
    /// The ring before an entry of a list within another.
    Ring,
    /// The bar before a condition that was refused.
    Bar,
    /// The tree to choose a context from.
    Picker,
    /// The edge around some of the others.
    Edge,
    /// How much is done of how much.
    Progress(u64, u64),
    /// The settings' picture of what is chosen.
    Preview,
    /// The help's list of keys.
    Keys(Table, TableLaid),
}

/// A dialog's body, laid out from its top left corner at zero.
#[derive(Default)]
pub(super) struct Inside {
    controls: Vec<(Id, Rect)>,
    pub(super) parts: Vec<(Rect, Part)>,
    height: f32,
}

/// What stands by the button that goes ahead, or over it, line under line.
#[derive(Default)]
pub(super) struct Beside {
    /// Each with the region that a tool is told it as, if it is.
    pub(super) lines: Vec<(Option<Region>, Rc<Laid>)>,
    /// How far they are apart.
    pub(super) gap: f32,
    /// How much height is kept for them at least.
    pub(super) least: f32,
}

impl Beside {
    /// Keeps the lines from its top that `fits` says there is room for, and hands back the rest.
    fn keep(&mut self, fits: impl Fn(&Self) -> bool) -> Vec<(Option<Region>, Rc<Laid>)> {
        let mut over = Vec::new();
        while !fits(self)
            && let Some(last) = self.lines.pop()
        {
            over.insert(0, last);
        }
        over
    }

    fn height(&self) -> f32 {
        let high: f32 = self.lines.iter().map(|(_, it)| it.height).sum();
        high + self.gap * self.lines.len().saturating_sub(1) as f32
    }
}

/// The parts of a row in this place: what stands for the row, and what stands for its quiet line where that `is_apart`.
fn parted(place: &Rect, row: &RowLaid, is_apart: bool) -> (Rect, Rect) {
    let at = if is_apart {
        place.top + row.more
    } else {
        place.bottom
    };
    (
        Rect {
            bottom: at,
            ..*place
        },
        Rect { top: at, ..*place },
    )
}

impl Inside {
    /// Says each piece of it that has a name, with its edges `down` from its top.
    fn each(&self, down: f32, each: &mut dyn FnMut(&Id, (f32, f32))) {
        let mut say = |id: &Id, place: &Rect| each(id, (down + place.top, down + place.bottom));
        self.controls.iter().for_each(|(id, place)| say(id, place));
        for (place, part) in &self.parts {
            match part {
                Part::Words(region, _) => say(&Id::Region(*region), place),
                Part::Row(id, laid, told) => {
                    let (name, more) = parted(place, laid, told.is_some());
                    say(id, &name);
                    if let Some(told) = told {
                        say(&Id::Region(*told), &more);
                    }
                }
                Part::Keys(..) => say(&Id::Region(Region::Keys), place),
                Part::Picker => say(&Id::Region(Region::Targets), place),
                _ => {}
            }
        }
    }

    /// Where the words of a region are.
    pub(super) fn words(&self, region: Region) -> Option<Rect> {
        let mut parts = self.parts.iter();
        let found = parts.find(|(_, it)| match it {
            Part::Words(own, _) => *own == region,
            Part::Row(id, _, told) => *id == Id::Region(region) || *told == Some(region),
            _ => false,
        });
        found.map(|(place, _)| *place)
    }

    /// Where what comes under what is there begins, this far below it.
    pub(super) fn next(&self, gap: f32) -> f32 {
        self.height + if self.height > 0.0 { gap } else { 0.0 }
    }

    /// Has it reach this far down at least.
    pub(super) fn grow(&mut self, bottom: f32) {
        self.height = self.height.max(bottom);
    }

    /// Adds something that isn't a control.
    pub(super) fn add(&mut self, place: Rect, part: Part) {
        self.grow(place.bottom);
        self.parts.push((place, part));
    }

    /// Adds a row under what is there, its words at the body's left edge, and `buttons` at its end, on the line of its name. A
    /// tool is `told` its quiet line as a region of its own, where the row is a control that doesn't say it.
    pub(super) fn put_row(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (id, row, told): (Id, &Row, Option<Region>),
        width: f32,
        buttons: Vec<(Id, (f32, f32))>,
    ) {
        let sizes: Vec<_> = buttons.iter().map(|it| it.1).collect();
        let laid = row.lay_with(ui.backend, theme, width, &sizes);
        let top = self.next(0.0);
        for ((id, _), place) in buttons.into_iter().zip(&laid.buttons) {
            self.put(id, place.moved(0.0, top));
        }
        let place = laid.own.moved(0.0, top);
        self.grow(top + laid.height);
        self.add(place, Part::Row(id, laid, told));
    }

    /// Ends a row, and what stands beneath it of the same thing, this far below that.
    pub(super) fn end_row(&mut self, theme: &Theme, width: f32, gap: f32) {
        let top = self.next(gap);
        self.add(
            Rect::new(0.0, top, width, top + theme.width.thin),
            Part::RowEnd,
        );
    }

    /// Adds a control.
    pub(super) fn put(&mut self, id: Id, place: Rect) {
        self.grow(place.bottom);
        self.controls.push((id, place));
    }

    /// Adds words under what is there, this far below it.
    pub(super) fn say(&mut self, region: Region, words: Rc<Laid>, gap: f32) {
        self.end_with(Some(region), words, gap);
    }

    /// The same, of words that a control may say already.
    fn end_with(&mut self, region: Option<Region>, words: Rc<Laid>, gap: f32) {
        let top = self.next(gap);
        let place = Rect::sized(Point::new(0.0, top), words.width.ceil(), words.height);
        let part = match region {
            Some(region) => Part::Words(region, words),
            None => Part::Said(words),
        };
        self.add(place, part);
    }
}

impl<F: Feed> Screen<F> {
    /// Shows the open dialog over the page, which it dims.
    pub(super) fn dialog(&mut self, ui: &mut Ui<'_, Id>, window: Rect) {
        let theme = self.theme.clone();
        let edge = theme.space.s + theme.width.thin;
        let most = theme.em(DIALOG).min(window.width() - 2.0 * theme.space.s);
        let of = |control| Id::Dialog(control);
        let close = glyph_button_size(ui, &theme, Some(ESCAPE));
        let title = ui.control(&of(InDialog::Top));
        let mut title = Job::new(
            title.map_or("", |it| it.name.as_str()),
            theme.title(theme.size.xl2),
        );
        let is_help = self.feed.state().dialog() == Some(&Dialog::Help);
        let width = if is_help {
            // As wide as what it holds, which is its header: the note under the keys breaks to fit.
            let whole = ui.backend.lay(title.clone()).width.ceil() + theme.space.s + close.0;
            (whole.max(self.keys(ui).1.size().0) + 2.0 * edge + 1.0).min(most)
        } else {
            most
        };
        let inner = (width - 2.0 * edge).max(1.0);
        // The ring around what has the keyboard needs some room.
        let reach = theme.focus_reach + theme.width.thick;
        // Close stands beside the title where the title's longest word has room, for which it may go into the sheet's
        // edge, as in the web client; else the title has a row of its own under it.
        let longest = ui.backend.lay(title.clone()).longest_word();
        let far = (edge - theme.width.thin - reach).max(0.0);
        let beside = inner - close.0 - theme.space.s;
        let most_beside = inner + far - close.0 - theme.space.xs2;
        let is_beside = longest <= most_beside;
        let (wide, over) = if is_beside {
            (beside.max(longest), (longest - beside).clamp(0.0, far))
        } else {
            (inner, 0.0)
        };
        title.width = wide.max(1.0);
        let title = ui.backend.lay(title);
        // The row that Close is in, how far down the title stands, and how high both are.
        let (row, down) = if is_beside {
            let row = title.height.max(close.1);
            (row, ((row - title.height) / 2.0).round())
        } else {
            (close.1, close.1 + theme.space.xs2)
        };
        let head = row.max(down + title.height);

        let confirm = of(InDialog::Confirm);
        let has_confirm = ui.control(&confirm).is_some();
        let button = if has_confirm {
            self.size(ui, &confirm, inner)
        } else {
            (0.0, 0.0)
        };
        // What is chosen stands by the button that goes ahead with it, where it can't scroll away: beside it, or over it.
        let beside = inner - button.0 - theme.space.s;
        let has_beside = beside >= theme.em(CHOSEN);
        let across = if has_beside { beside } else { inner };
        let is_steady = self.has_rules();
        let is_log = self.has_events();
        let mut said = if is_steady {
            self.foot_drawn(ui, across)
        } else if let Some(read) = self.events_read() {
            let words = self.lines(ui, &read, theme.small(theme.muted), inner);
            Beside {
                lines: vec![(Some(Region::EventsRead), words)],
                ..Beside::default()
            }
        } else {
            let chosen = self.chosen_beside(ui, across);
            Beside {
                least: chosen.as_ref().map_or(0.0, |_| self.beside_high()),
                lines: chosen
                    .map(|it| (Some(Region::Chosen), it))
                    .into_iter()
                    .collect(),
                ..Beside::default()
            }
        };
        let foot_of = |said: &Beside| {
            let words = said.height().max(said.least);
            match (has_confirm, has_beside || words == 0.0) {
                // Only a log says something there that goes ahead with nothing.
                (false, _) if is_log => words + theme.space.m,
                (false, _) => 0.0,
                (true, true) => button.1.max(words) + theme.space.m,
                (true, false) => button.1 + theme.space.xs2 + words + theme.space.m,
            }
        };
        let around_with = |foot: f32| 2.0 * (edge - reach) + head + theme.space.m + foot;
        // Where the window is small and there is much to say, the button stays in it, and the body keeps some room.
        let whole = window.height() - theme.em(2.0) - 6.0 - 2.0 * reach;
        let has_room = |said: &Beside| whole - around_with(foot_of(said)) >= theme.em(ROOM);
        let rest = said.keep(|said| !is_steady || has_room(said));
        let foot = foot_of(&said);
        let around = around_with(foot);
        // As a browser caps a modal dialog: by the window less 2em and 6 pixels.
        let room = (whole - around).max(40.0);
        // Once files were listed for upload the sheet ends where it did, whatever it holds since: a second press on the
        // button that sent them comes late, and lands on what stands in its place by then.
        let state = self.feed.state();
        let keeps = has_confirm && matches!(state.dialog(), Some(Dialog::Upload { .. }));
        let size = Point::new(window.width(), window.height());
        let of_this = (state.dialogs(), size);
        let kept = self.foot.filter(|it| keeps && (it.0, it.1) == of_this);
        let kept = kept.map(|(.., bottom)| bottom);
        let least = theme.em(1.0) + 3.0 + reach;
        let room = kept.map_or(room, |bottom| room.min(bottom - least - around).max(40.0));
        let room = if is_steady {
            room.min(theme.em(rules::HIGH) - around).max(40.0)
        } else {
            room
        };
        let mut inside = self.inside(ui, (inner, room - 2.0 * reach));
        for (region, words) in rest {
            inside.end_with(region, words, theme.space.xs);
        }
        let height = inside.height + 2.0 * reach;
        let shown = if is_steady || is_log {
            room
        } else {
            height.min(room)
        };
        let high = 2.0 * edge + head + theme.space.m + foot + shown - 2.0 * reach;
        let corner = window.center().moved(-width / 2.0, -high / 2.0);
        let top = kept
            .map_or(corner.y.round(), |bottom| bottom - high)
            .max(0.0);
        let corner = Point::new(corner.x.round(), top);
        self.foot = keeps.then_some((of_this.0, of_this.1, top + high));
        let sheet = Rect::sized(corner, width, high);
        ui.backend.fill(window, 0.0, theme.bg.scrim);
        self.sheet(ui, &Id::Region(Region::Dialog), sheet);
        let within = sheet.inset(edge, edge);

        let place = Rect::sized(within.corner(), title.width.ceil(), title.height);
        let place = place.moved(0.0, down);
        ui.place(&of(InDialog::Top), place);
        ui.backend.text(place.corner(), &title, None);
        // The focus comes here from the key that opened a dialog with nothing to choose first.
        if ui.is_marked(&of(InDialog::Top)) {
            ring(ui, &theme, place);
        }
        let at = Point::new(
            within.right + over - close.0,
            within.top + ((row - close.1) / 2.0).round(),
        );
        let place = Rect::sized(at, close.0, close.1);
        let id = of(InDialog::Close);
        let face = (glyph::octicons::X, Some(ESCAPE));
        glyph_button(ui, &theme, &id, face, place);
        if foot > 0.0 {
            let (wide, high) = button;
            let corner = Point::new(within.right - wide, within.bottom - high);
            self.put(ui, &confirm, Rect::sized(corner, wide, high));
            let mut top = within.bottom - foot + theme.space.m;
            if has_beside {
                top += ((foot - theme.space.m - said.height()) / 2.0).round();
            }
            for (region, words) in &said.lines {
                let at = Point::new(within.left, top);
                if let Some(region) = region {
                    let place = Rect::sized(at, words.width.ceil(), words.height);
                    ui.place(&Id::Region(*region), place);
                }
                ui.backend.text(at, words, None);
                top += words.height + said.gap;
            }
        }

        let top = within.top + head + theme.space.m - reach;
        let view = Rect::sized(Point::new(sheet.left, top), width, shown);
        let body = Id::Region(Region::Body);
        ui.place(&body, view);
        if is_log {
            self.show_events(ui, view, within.left);
            return;
        }
        let edges = theme.width.thin + theme.focus_reach;
        let place = (&body, view, edges);
        self.show_inside(ui, &theme, &inside, place, (within.left, reach));
    }

    /// Shows a dialog's body in its view, scrolled to what has the focus.
    fn show_inside(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: &Inside,
        place: (&Id, Rect, f32),
        (left, reach): (f32, f32),
    ) {
        let (_, view, _) = place;
        let height = inside.height + 2.0 * reach;
        // What has the focus: a choice's chosen option, or the whole control.
        let rows = inside.parts.iter().filter_map(|(place, part)| match part {
            Part::Row(id, ..) => Some((id, place)),
            _ => None,
        });
        let controls = inside.controls.iter().map(|(id, place)| (id, place));
        let mut controls = controls.chain(rows);
        let focus = controls.find(|(id, _)| ui.focus() == Some(id));
        let focus = focus.map(|(id, place)| {
            let is_row = is_row(id);
            let part = (!is_row).then(|| chosen_place(ui, theme, id, place.width()));
            let part = part.flatten();
            let part = part.map_or(*place, |it| it.moved(place.left, place.top));
            // As much of it as there is room for, as of a long list of warnings: from its top, with room for its ring.
            let bottom = (part.bottom + 2.0 * reach).min(part.top + view.height() - 2.0 * reach);
            (part.top, bottom)
        });
        // A row of the tree has the tree's whole frame in view, in which the tree brings it itself.
        let is_in_tree = matches!(ui.focus(), Some(Id::Dialog(InDialog::Row(_))));
        let mut parts = inside.parts.iter();
        let tree = parts.find(|(_, part)| is_in_tree && matches!(part, Part::Picker));
        let focus = focus.or(tree.map(|(place, _)| (place.top, place.bottom + 2.0 * reach)));
        let is_warnings = |id: &Id| *id == Id::Dialog(InDialog::Warnings);
        let warnings = inside.controls.iter().find(|(id, _)| is_warnings(id));
        let came = self.just_came(inside);
        let find = |id: &Id| {
            let Id::Region(region) = id else { return None };
            // As much of it as there is room for, from its top.
            let place = inside.words(*region)?;
            let bottom = place.bottom + 2.0 * reach;
            Some((place.top, bottom.min(place.top + view.height())))
        };
        // Each time one opens it is another, which starts at its top: the same dialog may be of another context, and what says so
        // stands there.
        let which = self.feed.state().dialogs();
        if self.body.0 != which {
            self.body = (which, Body::new(BODY));
        }
        let scrolled = Scrolled {
            height,
            focus,
            came,
            find: &find,
            pieces: &|each| inside.each(reach, each),
            apart: &[],
        };
        self.show_body(Which::Dialog, ui, theme, place, scrolled, |it, ui, top| {
            let top = top + reach;
            for (place, part) in &inside.parts {
                let place = place.moved(left, top);
                match part {
                    Part::Words(region, words) => {
                        ui.place(&Id::Region(*region), place);
                        ui.backend.text(place.corner(), words, None);
                    }
                    Part::Row(id, row, told) => {
                        let (name, more) = parted(&place, row, told.is_some());
                        ui.place(id, name);
                        if let Some(told) = told {
                            ui.place(&Id::Region(*told), more);
                        }
                        // What is pressed is what shows that it can be.
                        row.show(ui, theme, (id, name, name.right), false);
                    }
                    Part::RowEnd => row_line(ui, theme, place),
                    Part::Edge => {
                        let (round, thin) = (theme.radius.s, theme.width.thin);
                        ui.backend.edge(place, round, thin, theme.outline);
                    }
                    Part::Progress(done, all) => {
                        progress(ui.backend, theme, place, (*done, *all));
                    }
                    Part::Said(words) => ui.backend.text(place.corner(), words, None),
                    Part::Ring => {
                        ui.backend
                            .edge(place, place.width() / 2.0, theme.width.thin, theme.muted);
                    }
                    Part::Bar => ui.backend.fill(place, 0.0, theme.danger.stroke),
                    Part::Picker => it.show_picker(ui, theme, place),
                    Part::Preview => preview(ui, theme, place),
                    Part::Keys(table, laid) => {
                        ui.place(&Id::Region(Region::Keys), place);
                        for (index, cells) in laid.cells(place.corner()).into_iter().enumerate() {
                            let row = cells.iter().copied().reduce(Rect::join);
                            ui.place(&Id::Key(index, None), row.unwrap_or(place));
                            for (column, cell) in cells.into_iter().enumerate() {
                                ui.place(&Id::Key(index, Some(column)), cell);
                            }
                        }
                        table.show(ui, theme, laid, place.corner());
                    }
                }
            }
            for (id, place) in &inside.controls {
                let place = place.moved(left, top);
                if matches!(
                    id,
                    Id::Dialog(
                        InDialog::Occurrence(_) | InDialog::Uploaded(_) | InDialog::SavedAs(_)
                    )
                ) {
                    link(ui, theme, id, place);
                } else if is_warnings(id) {
                    // Lines scrolled part out of view end inside the ring, with the text's own margin from it.
                    let shown = place.cut(&view.inset(reach, reach));
                    ui.within(shown.inset(0.0, theme.space.xs), |ui| it.put(ui, id, place));
                } else {
                    it.put(ui, id, place);
                }
            }
            // The warnings scroll under their ring, which stays on the part in view.
            if let Some((_, place)) = warnings.filter(|(id, _)| ui.is_marked(id)) {
                let place = place.moved(left, top);
                ring(ui, theme, place.cut(&view.inset(reach, reach)));
            }
        });
    }

    /// Lays out what the open dialog holds, in a body this wide.
    fn inside(&self, ui: &mut Ui<'_, Id>, (width, room): (f32, f32)) -> Inside {
        match self.feed.state().dialog() {
            Some(Dialog::Settings) => self.settings(ui, width),
            Some(Dialog::Help) => self.help(ui, width),
            Some(Dialog::Citations { .. }) => self.citations(ui, width),
            Some(Dialog::Answers { .. }) if self.has_answers() => self.answers(ui, width),
            Some(Dialog::Upload { .. }) => self.upload(ui, (width, room)),
            Some(Dialog::Rules { .. }) if self.has_rules() => self.rules(ui, (width, room)),
            _ => self.form(ui, (width, room)),
        }
    }

    /// Words that break to fit a body this wide.
    pub(super) fn lines(
        &self,
        ui: &mut Ui<'_, Id>,
        text: &str,
        style: Style,
        width: f32,
    ) -> Rc<Laid> {
        let mut job = Job::new(text, style);
        job.width = width;
        ui.backend.lay(job)
    }

    /// What the dialog of an action is about, its fields, and why it didn't go ahead.
    fn form(&self, ui: &mut Ui<'_, Id>, (width, room): (f32, f32)) -> Inside {
        let theme = &self.theme;
        let gap = theme.space.xs;
        let mut inside = Inside::default();
        if let Some(subject) = self.subject_drawn(width) {
            inside.say(Region::Subject, ui.backend.lay(subject), gap);
        }
        if let Some(costs) = self.costs() {
            let words = self.lines(ui, &costs, theme.reading(theme.ink), width);
            inside.say(Region::Costs, words, gap);
        }
        let (filter, ids): (Vec<Id>, Vec<Id>) = self.body_ids().into_iter().partition(is_in_filter);
        let name = Id::Dialog(InDialog::Name);
        let after = ids.iter().position(|id| *id == name).map_or(0, |at| at + 1);
        let (first, rest) = ids.split_at(after);
        self.flown(ui, &mut inside, first, width);
        if let Some(problem) = self.feed.state().problem(Field::Name) {
            let words = self.lines(ui, &problem, theme.small(theme.danger.ink), width);
            let at = Point::new(0.0, inside.next(theme.space.xs3));
            let place = Rect::sized(at, words.width.ceil(), words.height);
            inside.add(place, Part::Said(words));
        }
        self.flown(ui, &mut inside, rest, width);
        if !filter.is_empty() {
            self.conditions(ui, &mut inside, filter, width);
        }
        if self.chosen_in_tree().is_some() || self.is_done_by_choice() {
            let high = self.picker_height(ui, room);
            let place = Rect::sized(Point::new(0.0, inside.next(gap)), width, high);
            inside.add(place, Part::Picker);
        }
        if let Some(trouble) = ui.control(&Id::Region(Region::Trouble)) {
            let words = self.lines(ui, &trouble.name, theme.reading(theme.danger.ink), width);
            inside.say(Region::Trouble, words, gap);
        }
        inside
    }

    /// Lays controls out under what is there, as many in a row as have room.
    pub(super) fn flown(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, ids: &[Id], width: f32) {
        let gap = self.theme.space.xs;
        let start = inside.next(gap);
        let sizes: Vec<_> = ids.iter().map(|id| self.size(ui, id, width)).collect();
        let body = Rect::new(0.0, start, width, start);
        let (places, _) = flow(body, (gap, gap), sizes);
        for (id, place) in ids.iter().zip(places) {
            inside.put(id.clone(), place);
        }
    }

    /// The settings: the rows of the theme with a picture of it beside them, or below where there is no room, and
    /// what the keyboard does.
    fn settings(&self, ui: &mut Ui<'_, Id>, width: f32) -> Inside {
        let theme = &self.theme;
        let mut inside = Inside::default();
        let title = theme.title(theme.size.xl);
        let words = self.lines(ui, THEME, title.clone(), width);
        inside.say(Region::Theme, words, 0.0);
        let start = inside.height + theme.space.xs2;
        let gap = theme.space.s;
        let is_beside = width >= theme.em(BESIDE);
        let wide = if is_beside {
            ((width - gap) * ROWS).floor()
        } else {
            width
        };
        let mut top = start;
        let (rows, rest): (Vec<_>, Vec<_>) = self.body_ids().into_iter().partition(is_row);
        for id in rows {
            let high = self.size(ui, &id, wide).1;
            let place = Rect::sized(Point::new(0.0, top), wide, high);
            top = place.bottom + theme.space.xs3;
            inside.controls.push((id, place));
        }
        let bottom = top - theme.space.xs3;
        let at = if is_beside {
            Point::new(wide + gap, start)
        } else {
            Point::new(0.0, bottom + gap)
        };
        let across = width - at.x;
        let high = preview_height(ui, theme, across);
        let place = Rect::sized(at, across, high);
        inside.parts.push((place, Part::Preview));
        inside.height = bottom.max(place.bottom);
        for id in rest {
            if id == Id::Dialog(InDialog::Shortcuts) {
                let words = self.lines(ui, KEYBOARD, title.clone(), width);
                inside.say(Region::Keyboard, words, theme.space.m);
                inside.height += theme.space.xs2;
            } else {
                inside.height += gap;
            }
            let (across, high) = self.size(ui, &id, width);
            let place = Rect::sized(Point::new(0.0, inside.height), across.min(width), high);
            inside.height = place.bottom;
            inside.controls.push((id, place));
        }
        inside
    }

    /// The keys of the page as a table, laid out as narrow as they are.
    fn keys(&self, ui: &mut Ui<'_, Id>) -> (Table, TableLaid) {
        let table = table(self.feed.state().settings().has_shortcuts);
        let laid = table.lay(ui, &self.theme, 0.0, f32::INFINITY);
        (table, laid)
    }

    /// The help: the keys, and what a screen reader's person does to press them.
    fn help(&self, ui: &mut Ui<'_, Id>, width: f32) -> Inside {
        let theme = &self.theme;
        let mut inside = Inside::default();
        let table = self.keys(ui).0;
        let laid = table.lay(ui, theme, 0.0, width);
        let (wide, high) = laid.size();
        let place = Rect::sized(Point::ZERO, wide, high);
        inside.parts.push((place, Part::Keys(table, laid)));
        inside.height = high;
        let words = self.lines(ui, NOTE, theme.small(theme.muted), width);
        inside.say(Region::Note, words, theme.space.s);
        inside
    }

    /// The citations: each handle with its number, and under it every place it stands for, as a link to the item.
    fn citations(&self, ui: &mut Ui<'_, Id>, width: f32) -> Inside {
        let theme = &self.theme;
        let mut inside = Inside::default();
        let (inset, line) = (theme.space.m, theme.reading(theme.ink).line);
        let occurrences = self.feed.state().occurrences();
        let mut count = 0;
        let mut last = None;
        let mut top = 0.0;
        for (handle, at) in occurrences {
            if last != Some(handle) {
                last = Some(handle);
                count += 1;
                if count > 1 {
                    top += theme.space.xs2;
                }
                let number = ui.words(&format!("{count}."), theme.reading(theme.muted));
                let far = (inset - theme.space.xs3 - number.width).max(0.0);
                let words = self.lines(ui, handle, theme.reading(theme.ink), width - inset);
                let place = Rect::sized(Point::new(far, top), number.width, number.height);
                inside.parts.push((place, Part::Said(number)));
                let corner = Point::new(inset.max(place.right + theme.space.xs3), top);
                let place = Rect::sized(corner, words.width, words.height);
                top = place.bottom;
                inside.parts.push((place, Part::Said(words)));
            }
            let dot = (theme.text * RING).round();
            let ring = Point::new(
                2.0 * inset - theme.space.xs - dot,
                top + ((line - dot) / 2.0).round(),
            );
            inside.parts.push((Rect::sized(ring, dot, dot), Part::Ring));
            let cited = CitedPlace {
                handle: handle.to_owned(),
                at: at.clone(),
            };
            let id = Id::Dialog(InDialog::Occurrence(Box::new(cited)));
            let body = Rect::new(2.0 * inset, top, width, top);
            let named = link_size(ui, theme, &id, body.width());
            let place = self.lines(ui, &place_of(at), theme.small(theme.muted), body.width());
            let sizes = vec![named, (place.width.ceil(), place.height.max(line))];
            let (places, bottom) = flow(body, (theme.space.xs3, 0.0), sizes);
            if let [name, said] = places[..] {
                inside.controls.push((id, name));
                let down = ((said.height() - place.height) / 2.0).round() + 1.0;
                inside
                    .parts
                    .push((said.moved(0.0, down), Part::Said(place)));
            }
            top = bottom;
        }
        inside.height = top;
        inside
    }

    /// Declares what is in the open dialog: its heading and Close, its body, which scrolls, and the button that goes
    /// ahead, with which context is chosen before it.
    pub(super) fn declare_dialog<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let state = self.feed.state();
        let (head, rest) = self.before(controls, |id| band(id) != Some(Band::Head));
        let (body, foot) = self.before(rest, |id| band(id) == Some(Band::Foot));
        self.declare_controls(page, head, leave);
        let around = Region::Body;
        page.open(Id::Region(around), self.region(around), Vec::new());
        if self.has_events() {
            self.declare_events(page);
            page.close();
            self.declare_said(page, [(Region::EventsRead, true)]);
            return;
        }
        self.body.1.declare(page);
        if self.has_rules() {
            self.declare_rules(page, body, leave);
            page.close();
            let said = self.foot_of_rules();
            self.declare_said(page, said.regions().map(|it| (it, true)));
            self.declare_controls(page, foot, leave);
            return;
        }
        if self.has_answers() {
            self.declare_answers(page, leave);
            page.close();
            return;
        }
        if state.dialog() == Some(&Dialog::Help) {
            self.declare_help(page);
        }
        self.declare_said(
            page,
            [
                (Region::Subject, self.subject().is_some()),
                (Region::Costs, self.costs().is_some()),
                (Region::Trouble, state.trouble().is_some()),
            ],
        );
        let is_choose = |id: &Id| *id == Id::Dialog(InDialog::Choose);
        let (body, uploads) = self.before(body, is_choose);
        for at in body {
            match at {
                Focus::Dialog(InDialog::Row(_)) => {
                    self.declare_picker(page);
                    continue;
                }
                Focus::Dialog(InDialog::Palette) => {
                    self.declare_said(page, [(Region::Theme, true)]);
                }
                Focus::Dialog(InDialog::Shortcuts) => {
                    self.declare_said(page, [(Region::Keyboard, true)]);
                }
                _ => {}
            }
            self.declare_control(page, at, leave);
        }
        self.declare_uploads(page, uploads, leave);
        page.close();
        let is_choosing = !foot.is_empty() && self.chosen_in_tree().is_some();
        self.declare_said(page, [(Region::Chosen, is_choosing)]);
        self.declare_controls(page, foot, leave);
    }

    /// The controls in the open dialog's body, in order.
    fn body_ids(&self) -> Vec<Id> {
        self.ids(|id| band(id) == Some(Band::Body))
    }
}

/// The bands of a dialog, from its top.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Band {
    /// Its heading and Close, which stay.
    Head,
    /// What scrolls between the others.
    Body,
    /// The button that goes ahead, which stays.
    Foot,
}

/// The band of the open dialog that a control is in, where it is one of a dialog's: the page and the drawing both ask here.
fn band(id: &Id) -> Option<Band> {
    let Id::Dialog(control) = id else {
        return None;
    };
    Some(match control {
        InDialog::Top | InDialog::Close => Band::Head,
        InDialog::Confirm => Band::Foot,
        _ => Band::Body,
    })
}

/// What the part of the settings that says how it looks is called, and the one that says what keys do.
pub(super) const THEME: &str = "Theme";
pub(super) const KEYBOARD: &str = "Keyboard";

/// Whether a control is a row of the settings, one value between arrows.
pub(super) fn is_row(id: &Id) -> bool {
    matches!(id, Id::Dialog(control) if control.is_setting())
}
