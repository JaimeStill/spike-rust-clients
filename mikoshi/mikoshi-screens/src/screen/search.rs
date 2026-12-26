//! What a search found as it shows: by which filters it was asked, how many matches there are and for what, and each with
//! its words marked, in the web client's order. The head stays while the matches scroll.

use super::items::LEAST;
use super::names::offered;
use super::page::refusal;
use super::places::Shows;
use super::session::{Placed, fit};
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::filter::{Arity, Condition, Value};
use mikoshi_domain::id::ItemId;
use mikoshi_domain::phrase::Phrase;
use mikoshi_domain::search::{Conditions, Semantic};
use mikoshi_domain::time::Zone;
use mikoshi_state::focus::{Focus, InView};
use mikoshi_state::kit::load::Load;
use mikoshi_state::request::Found;
use mikoshi_state::state::State;
use mikoshi_state::view::{SearchView, View};
use native_components::{Entries, Entry, Marked, Theme, hint_all, in_lines, line};
use native_interface::aria::Role;
use native_interface::{Control, Many};
use native_surface::{Job, Point, Rect};
use native_view::{Page, Ui};
use std::collections::HashMap;
use std::rc::Rc;

/// What is said where nothing was asked.
const PROMPT: &str = "Search document names and content.";
/// What is said, before the reason, of a search that failed.
const UNFOUND: &str = "Couldn't search.";
/// What a tool is told the matches are called.
pub(super) const MATCHES: &str = "Matches";
/// Where a match is found, as the web client says it: the service searches what is in the items, names among that.
const WHERE: &str = "in content";
/// How many lines may say how the search stands. A query is as long as whoever wrote it wants, and the matches keep their
/// room.
const MOST: usize = 3;

/// The conditions on one line, times as the person's own clock shows them.
fn summary(conditions: &Conditions, zone: (&Zone, &str)) -> String {
    let said = conditions.as_slice().iter().map(|it| said(it, zone));
    said.collect::<Vec<_>>().join(" \u{b7} ")
}

/// A condition as it is typed, with what follows a time in this zone.
fn said(condition: &Condition, (zone, after): (&Zone, &str)) -> String {
    let (field, op) = (condition.field(), condition.op());
    if op.arity() == Arity::None {
        return format!("{field} {}", op.as_str());
    }
    let values = condition.values().iter().map(|value| match value {
        Value::Time(moment) => {
            let local = moment.local(zone).to_string().replace('T', " ");
            format!("{local}{after}")
        }
        value => value.to_string(),
    });
    let values: Vec<String> = values.collect();
    format!("{field} {} {}", op.as_str(), values.join(", "))
}

/// How many matches there are, and for what.
fn counted(found: &Found) -> String {
    let (query, matches) = (found.query.as_str(), &found.matches);
    let (shown, total) = (matches.found.len(), matches.total);
    match (shown, total) {
        // Those that can't be read stand in the list, each with why.
        (0, 0) if matches.unreadable.is_empty() => {
            format!("No matches for \u{201c}{query}\u{201d}")
        }
        (_, 1) => format!("1 match for \u{201c}{query}\u{201d}"),
        _ if shown < total => {
            format!("{shown} of {total} matches for \u{201c}{query}\u{201d}")
        }
        _ => format!("{total} matches for \u{201c}{query}\u{201d}"),
    }
}

/// What the matches on view are found by, kept as long as the answer is. Where the words stand in each is worked out as it
/// is laid out, which only those in view are.
pub(super) struct Results {
    /// Which answer they came in ([`SearchView::edition`]).
    edition: u64,
    /// The place of each.
    at: HashMap<(Sha256, ItemId), usize>,
    /// What was asked, as it is marked.
    phrase: Phrase,
}

impl Results {
    fn new(edition: u64, found: &Found) -> Self {
        let matches = found.matches.found.iter().enumerate();
        Self {
            edition,
            at: matches
                .map(|(index, it)| ((it.text_sha256, it.item), index))
                .collect(),
            phrase: Phrase::new(&found.query),
        }
    }

    fn marked(&self, text: &str) -> Marked {
        Marked::new(text, self.phrase.places_in(text))
    }
}

/// The matches on view as the rows of a list, and after them a line that says why for each that can't be read.
pub(super) struct Rows<'a> {
    state: &'a State,
    found: &'a Found,
    results: Rc<Results>,
    theme: &'a Theme,
}

impl<'a> Rows<'a> {
    fn new(state: &'a State, results: Rc<Results>, theme: &'a Theme) -> Option<Self> {
        let found = searched(state)?.found()?;
        let rows = Self {
            state,
            found,
            results,
            theme,
        };
        (Many::count(&rows) > 0).then_some(rows)
    }

    /// Why the text at this place can't be read.
    fn unread(&self, index: usize) -> Option<String> {
        let after = index.checked_sub(self.found.matches.found.len())?;
        self.found
            .matches
            .unreadable
            .get(after)
            .map(ToString::to_string)
    }

    fn link(&self, index: usize) -> Option<Control<Command>> {
        let found = self.found.matches.found.get(index)?;
        let at = Focus::View(InView::Match(found.text_sha256, found.item));
        let own = self.state.control(&at)?;
        Some(Control {
            refused: refusal(&own.kind).map(ToString::to_string),
            about: Some(format!("{WHERE}, {}", found.snippet)),
            ..Control::new(own.label, own.kind.map(offered))
        })
    }
}

impl Many<Id, Command> for Rows<'_> {
    fn count(&self) -> usize {
        self.found.matches.found.len() + self.found.matches.unreadable.len()
    }

    fn id(&self, index: usize) -> Id {
        match self.found.matches.found.get(index) {
            Some(own) => Id::View(InView::Match(own.text_sha256, own.item)),
            None => Id::Region(Region::Damaged(index)),
        }
    }

    fn index(&self, id: &Id) -> Option<usize> {
        match id {
            Id::View(InView::Match(text, item)) => self.results.at.get(&(*text, *item)).copied(),
            Id::Region(Region::Damaged(index)) => {
                Some(*index).filter(|it| self.unread(*it).is_some())
            }
            _ => None,
        }
    }

    fn control(&self, index: usize) -> Control<Command> {
        self.link(index).unwrap_or_else(|| {
            let why = self.unread(index).unwrap_or_default();
            Control::inert(why, Role::Text)
        })
    }

    fn version(&self) -> u64 {
        self.results.edition
    }

    fn stop(&self) -> Option<usize> {
        None
    }

    fn is_passed(&self, index: usize) -> bool {
        index >= self.found.matches.found.len()
    }
}

impl Entries<Id, Command> for Rows<'_> {
    fn entry(&self, index: usize) -> Result<Entry, String> {
        let Some(own) = self.found.matches.found.get(index) else {
            return Err(self.unread(index).unwrap_or_default());
        };
        let name = own.name.as_deref().map(|it| self.results.marked(it));
        Ok(Entry {
            // One whose name could not be read shows its id.
            name: name.unwrap_or_else(|| own.item.to_string().into()),
            status: (WHERE.to_owned(), self.theme.muted),
            parts: vec![self.results.marked(&own.snippet)],
        })
    }

    fn is_roomy(&self) -> bool {
        true
    }
}

fn searched(state: &State) -> Option<&SearchView> {
    match state.view() {
        View::Search(view) => Some(view),
        _ => None,
    }
}

impl<F: Feed> Screen<F> {
    fn searched(&self) -> Option<&SearchView> {
        searched(self.feed.state())
    }

    /// Whether a search shows.
    pub(super) fn has_search(&self) -> bool {
        self.searched().is_some()
    }

    /// How many filters the search that shows has.
    pub(super) fn filters_applied(&self) -> usize {
        let view = self.searched();
        view.map_or(0, |it| it.conditions().as_slice().len())
    }

    /// Those filters on one line.
    pub(super) fn filters_said(&self) -> String {
        let state = self.feed.state();
        let zone = (state.zone(), if state.lacks_zone() { " UTC" } else { "" });
        let view = self.searched();
        view.map_or_else(String::new, |it| summary(it.conditions(), zone))
    }

    /// How the search stands: what it is for, that it is under way, or how many matches it has.
    pub(super) fn found_said(view: &SearchView) -> String {
        let Some(asked) = view.asked() else {
            return PROMPT.to_owned();
        };
        match &asked.found {
            Load::Reading(_) => format!(
                "Searching for \u{201c}{}\u{201d}\u{2026}",
                asked.query.as_str()
            ),
            Load::Ready(found) => counted(found),
            // Why is told as what failed.
            Load::Failed(_) => String::new(),
        }
    }

    /// What a tool is told as that changes: by which filters as well, which a person sees over it.
    pub(super) fn found_told(&self, said: String) -> String {
        match self.filters_said() {
            by if by.is_empty() || said.is_empty() || !self.has_asked() => said,
            by => format!("{said}, filtered by {by}"),
        }
    }

    fn has_asked(&self) -> bool {
        self.searched().is_some_and(|it| it.asked().is_some())
    }

    /// Why the search failed.
    pub(super) fn unfound(view: &SearchView) -> Option<String> {
        let error = view.asked()?.found.error()?;
        Some(format!("{UNFOUND} {error}"))
    }

    /// Why the search that shows was by words alone.
    pub(super) fn lexical_only(&self) -> Option<String> {
        match &self.searched()?.asked()?.found {
            Load::Ready(Found {
                semantic: Semantic::LexicalOnly(why),
                ..
            }) => Some(format!("Lexical only: {why}")),
            _ => None,
        }
    }

    /// Declares the matches that show, in a region of their own.
    pub(super) fn declare_matches<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let results = self.results();
        let rows = results.and_then(|it| Rows::new(self.feed.state(), it, &self.theme));
        if let Some(rows) = rows {
            let listed = Region::Listed;
            page.open(Id::Region(listed), self.region(listed), Vec::new());
            self.here.items.declare(page, rows);
            page.close();
        }
    }

    /// Shows them in their place.
    pub(super) fn show_matches(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        ui.place(&Id::Region(Region::Listed), place);
        let results = self.results();
        if let Some(rows) = results.and_then(|it| Rows::new(self.feed.state(), it, theme)) {
            self.here.items.show(ui, theme, place, &rows);
        }
    }

    /// What the matches that show say, made once for each answer they come in.
    fn results(&self) -> Option<Rc<Results>> {
        let view = self.searched()?;
        let found = view.found()?;
        let mut kept = self.results.borrow_mut();
        let known = kept.as_ref().filter(|it| it.edition == view.edition());
        if let Some(known) = known {
            return Some(Rc::clone(known));
        }
        let made = Rc::new(Results::new(view.edition(), found));
        *kept = Some(Rc::clone(&made));
        Some(made)
    }

    /// Finds the place of everything, from the top left of `inside` down.
    pub(super) fn arrange_search(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        inside: Rect,
        tools: Vec<Id>,
    ) -> Placed {
        let (width, space, reach) = (inside.width(), theme.space, theme.focus_reach);
        let (mut placed, tools) = self.masthead(ui, width, tools);
        let top = placed.rule + space.s;
        // The heading that a person comes to is this one, and not the path. The button stands at the end of its line.
        let head = Id::View(InView::Top);
        placed.controls.retain(|(id, _)| *id != head);
        let name = ui.control(&head).map_or("", |it| it.name.as_str());
        let words = ui.words(name, theme.title(theme.size.xl2));
        let filters = Id::View(InView::Filters);
        let (wide, high) = self.size(ui, &filters, width);
        let row = words.height.max(high);
        let middle = |high: f32| top + ((row - high) / 2.0).round();
        let place = Point::new(0.0, middle(words.height));
        let place = Rect::sized(place, words.width.ceil(), words.height);
        placed.said.push((place.corner(), words));
        placed.controls.push((head, place));
        let corner = Point::new((width - wide).max(0.0), middle(high));
        placed
            .controls
            .push((filters, Rect::sized(corner, wide, high)));
        // Each of these is a line high whatever it says, so that nothing moves as it comes.
        let mut top = top + row + space.xs2;
        for region in [Region::Summary, Region::Lexical] {
            let place = Rect::new(0.0, top, width, top + theme.small(theme.muted).line);
            top = place.bottom;
            placed.lines.push((Id::Region(region), place));
        }
        top += space.xs2;
        top = self.arrange_found(ui, theme, (top, width), &mut placed) + space.xs2;

        let reload = Id::View(InView::Reload);
        if tools.contains(&reload) {
            let (wide, high) = self.size(ui, &reload, width - 2.0 * reach);
            let place = Rect::sized(Point::new(reach, top), wide, high);
            placed.controls.push((reload, place));
            top = place.bottom + space.xs2;
        }
        let shows = self.searched().filter(|it| it.found().is_some());
        let shows = shows.map(|it| Shows::Answer(it.edition()));
        self.here.turn_to(shows);
        let results = self.results();
        if let Some(rows) = results.and_then(|it| Rows::new(self.feed.state(), it, theme)) {
            let least = LEAST * theme.reading(theme.ink).line;
            let room = inside.height() - top - space.s;
            let room = fit(reach, inside, room, least);
            let high = self.here.items.fit(ui, theme, (width, room), &rows);
            let place = Rect::new(0.0, top, width, top + high);
            top = place.bottom;
            placed.items = Some(place);
        }
        placed.bottom = top + space.s;
        placed
    }

    /// Finds the place of how the search stands, which shows without its filters that a tool is told with it, or of why it failed, and returns its bottom.
    fn arrange_found(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (top, width): (f32, f32),
        placed: &mut Placed,
    ) -> f32 {
        let reach = theme.focus_reach;
        let quiet = theme.notes();
        let view = self.searched();
        let Some(error) = view.and_then(|it| it.asked()?.found.error()) else {
            // It breaks where it has no room, and stands a line high while it says nothing.
            let said = view.map(Self::found_said).unwrap_or_default();
            let line = quiet.line;
            let words = in_lines(ui, &said, (quiet, width - 2.0 * reach), MOST);
            let bottom = top + words.0.height.max(line);
            let place = Rect::new(reach, top, width - reach, bottom);
            placed.lines.push((Id::Region(Region::Standing), place));
            return bottom;
        };
        let loud = theme.notes().weighing(theme.strong);
        let color = theme.danger.ink;
        let mut job = Job::new(UNFOUND, native_surface::Style { color, ..loud });
        job.push(&format!(" {error}"), quiet);
        job.width = width - 2.0 * reach;
        let words = ui.backend.lay(job);
        let bottom = top + words.height;
        placed.says(ui, Region::Unlisted, Point::new(reach, top), words);
        bottom
    }

    /// Shows a line that is one line whatever it says, or how the search stands, in a few. That shows alone, where a tool is
    /// told its filters with it.
    pub(super) fn show_line(&self, ui: &mut Ui<'_, Id>, theme: &Theme, id: &Id, place: Rect) {
        if let (Id::Region(Region::Standing), Some(view)) = (id, self.searched()) {
            let said = Self::found_said(view);
            let (words, is_whole) = in_lines(ui, &said, (theme.notes(), place.width()), MOST);
            ui.place(id, place);
            ui.backend.text(place.corner(), &words, None);
            if !is_whole {
                hint_all(ui, theme, id, place);
            }
            return;
        }
        let words = ui.control(id).map(|it| it.name.to_string());
        if let Some(words) = words.filter(|it| !it.is_empty()) {
            let style = theme.small(theme.muted);
            line(ui, theme, (id, &words), (place, style));
        }
    }
}
