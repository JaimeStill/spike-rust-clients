//! The header, across the top: the web client's controls in its order, each a glyph, around the search.
//!
//! How much of it shows is decided as a frame begins, from the room there is, as the actions on what shows are, so that the page
//! that is declared and the picture that is drawn have the same. The keys beside the glyphs go first. Then the search is a
//! button, which has the field take the whole row for as long as a person is in it. Then what matters least goes into a menu.

use super::controls::count;
use super::names::asked;
use super::page::{Leave, NOT_UPDATING};
use super::{Command, Id, Region, Screen, TITLE};
use crate::Feed;
use mikoshi_state::command::Command as Asked;
use mikoshi_state::focus::{BINDINGS, Binding, Focus, InHeader};
use native_components::glyph::octicons;
use native_components::layout::{Align, Breadth, Part};
use native_components::{
    Action, Actions, Contents, Kind, field_height, glyph_button, glyph_size, name_hint, ring,
    small_button, small_button_width,
};
use native_interface::{Control, Key, Kind as Does};
use native_surface::{Backend, Job, Rect, Segment};
use native_view::{Page, Ui};

/// How wide the search is at the least where it stands among the others, in em.
const SEARCH: f32 = 10.0;
/// What the button of the menu is called, and the one that ends the search.
const MORE: &str = "More of the app";
const END: &str = "Close the search";

const FIELD: Id = Id::Header(InHeader::Search);

/// What shows without a menu to go into: the search, the way to the contexts, and what waits for a person. Then the others, of
/// which the last goes first.
const BY_WORTH: [InHeader; 9] = [
    InHeader::Search,
    InHeader::Contexts,
    InHeader::Notices,
    InHeader::Back,
    InHeader::Upload,
    InHeader::Forward,
    InHeader::Settings,
    InHeader::Help,
    InHeader::Signals,
];
const ALWAYS: usize = 3;

/// How much of the header there is room for.
#[derive(Default)]
pub(super) struct Head {
    /// Whether its keys stand beside the glyphs.
    has_keys: bool,
    /// Whether the search is a button, for want of room for its field.
    is_folded: bool,
    /// Whether a person is in the search where that is so: its field has the whole row.
    searches: bool,
    /// How high the row was that the field takes, so that nothing beneath it moves.
    high: f32,
    /// What shows and what is in the menu, where the search is a button.
    pub(super) actions: Actions<Id>,
}

/// The icon of each control that has one.
fn icon(control: InHeader) -> Option<&'static [Segment]> {
    Some(match control {
        InHeader::Contexts => octicons::SIDEBAR,
        InHeader::Back => octicons::ARROW_LEFT,
        InHeader::Forward => octicons::ARROW_RIGHT,
        InHeader::Home => return None,
        InHeader::Search => octicons::SEARCH,
        InHeader::Upload => octicons::UPLOAD,
        InHeader::Notices => octicons::BELL,
        InHeader::Signals => octicons::PULSE,
        InHeader::Help => octicons::QUESTION,
        InHeader::Settings => octicons::GEAR,
    })
}

/// Every control of the header with its keys, in its order.
fn bound() -> impl Iterator<Item = (InHeader, Binding)> {
    let all = BINDINGS.into_iter();
    all.filter_map(|it| Some((it.does.in_header()?, it)))
}

/// Whether it stands before the app's name.
fn is_way(id: &Id) -> bool {
    matches!(
        id,
        Id::Header(InHeader::Contexts | InHeader::Back | InHeader::Forward)
    )
}

/// Where the focus goes from one of these that is gone: a button to the menu that it went into, the menu to what it held, and
/// the search from its field to its button and back.
pub(super) fn instead_of(id: &Id) -> Vec<Id> {
    match id {
        &FIELD | Id::EndSearch => vec![Id::ShowSearch],
        Id::ShowSearch => vec![FIELD],
        Id::Header(_) => vec![Id::HeaderMenu],
        _ => BY_WORTH[ALWAYS..]
            .iter()
            .map(|it| Id::Header(*it))
            .collect(),
    }
}

impl<F: Feed> Screen<F> {
    /// How far the header's row is from the window's edges, how wide it is, and how wide what stands for the app's name is: the
    /// title, or that nothing updates, which is to need no more room as it comes.
    fn header_row(&self, backend: &mut dyn Backend) -> (f32, f32, f32) {
        let theme = &self.theme;
        let gutter = match Breadth::of(self.wide) {
            Breadth::Wide => theme.space.s,
            _ => theme.space.xs,
        };
        let title = backend.lay(Job::new(TITLE, theme.title(theme.size.xl)));
        let sign = small_button_width(backend, theme, NOT_UPDATING);
        let named = title.width.ceil().max(sign);
        (gutter, self.wide - 2.0 * gutter, named)
    }

    /// Decides how much of the header shows, in a window as wide as this frame's.
    pub(super) fn fit_header(&mut self, backend: &mut dyn Backend) {
        let theme = &self.theme;
        let (_, width, named) = self.header_row(backend);
        let (gap, close, ways) = (theme.space.xs, theme.space.xs2, theme.space.xs3);
        let mut wide = |has_keys: bool| {
            let mut all = named + theme.em(SEARCH) + 3.0 * gap;
            for (control, binding) in bound().filter(|it| icon(it.0).is_some()) {
                if control == InHeader::Search {
                    continue;
                }
                let key = binding.mark().filter(|_| has_keys);
                let between = if is_way(&Id::Header(control)) {
                    ways
                } else {
                    close
                };
                all += glyph_size(backend, theme, key.as_deref()).0 + between;
            }
            all - ways - close
        };
        let has_keys = wide(true) <= width;
        let is_folded = !has_keys && wide(false) > width;
        let actions = if is_folded {
            let all = BY_WORTH.iter().filter_map(|control| {
                let id = match control {
                    InHeader::Search => Id::ShowSearch,
                    control => Id::Header(*control),
                };
                Some(Action {
                    id,
                    name: self.control(&Focus::Header(*control))?.name.to_string(),
                    others: Vec::new(),
                    icon: icon(*control)?,
                    destroys: false,
                })
            });
            let all = all.collect();
            // Of the gaps around the name one is counted with the buttons.
            let room = width - named - 2.0 * gap;
            Actions::icons(backend, theme, (all, ALWAYS), room)
        } else {
            Actions::default()
        };
        self.head = Head {
            has_keys,
            is_folded,
            actions,
            searches: is_folded && self.head.searches,
            high: self.head.high,
        };
    }

    /// Has the search's field take the row, where it is a button: the focus is asked for there, which it has to have a place for.
    pub(super) fn begin_search(&mut self) {
        self.head.searches = self.head.is_folded;
    }

    /// Has the header back in its place.
    pub(super) fn end_search(&mut self) {
        self.head.searches = false;
    }

    /// Takes in that the focus is on this now, which ends the search where it is elsewhere.
    pub(super) fn note_search(&mut self, id: &Id) {
        if *id == FIELD {
            self.begin_search();
        } else if *id != Id::EndSearch {
            self.end_search();
        }
    }

    /// Whether the header has room for its keys.
    pub(super) fn shows_keys(&self) -> bool {
        self.head.has_keys
    }

    /// The key that shows beside a control, if one does: the hint of the others has it.
    pub(super) fn has_key_beside(&self, control: InHeader) -> bool {
        let mut all = bound().filter(|it| it.0 == control);
        control == InHeader::Search
            || self.head.has_keys && all.any(|(_, binding)| binding.mark().is_some())
    }

    /// Declares it, what is said in the name's place among it.
    pub(super) fn declare_header(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let field = Focus::Header(InHeader::Search);
        if self.head.searches {
            self.declare_control(page, &field, leave);
            let end = Control::button(END, Command::EndSearch);
            page.open(
                Id::EndSearch,
                end,
                vec![(Key::Escape.into(), Command::EndSearch)],
            );
            page.close();
            return;
        }
        let hidden = self.head.actions.in_menu();
        let is_hidden = |at: &Focus| {
            let own = super::names::name(at);
            hidden.iter().any(|it| Some(&it.id) == own.as_ref())
        };
        let shown: Vec<_> = controls
            .iter()
            .filter(|it| !is_hidden(it))
            .cloned()
            .collect();
        let (ways, rest) = self.before(&shown, |id| !is_way(id));
        self.declare_controls(page, ways, leave);
        let is_cut_off = self.feed.state().unreachable().is_some();
        self.declare_said(page, [(Region::NotUpdating, is_cut_off)]);
        for at in rest {
            if self.head.is_folded && *at == field {
                let about = self.feed.state().search_prompt();
                let shows = Control {
                    about: Some(about),
                    ..Control::button(InHeader::Search.name(), asked(Asked::EditSearch))
                };
                page.add(Id::ShowSearch, shows);
            } else {
                self.declare_control(page, at, leave);
            }
        }
        let options = self.menu_of(hidden, controls);
        if !options.is_empty() {
            // What is counted over it is said with what it counts.
            let counted = hidden.iter().filter(|it| self.counted(&it.id) > 0);
            let counted: Vec<&str> = counted.map(|it| it.name.as_str()).collect();
            let more = Control {
                about: (!counted.is_empty()).then(|| counted.join(". ")),
                ..Control::new(MORE, Does::Menu { options })
            };
            page.add(Id::HeaderMenu, more);
        }
    }

    /// Shows the header, and returns its bottom. While what shows isn't kept up to date that is said in the title's place, as
    /// messengers say there that they connect: the header keeps room for either, so nothing moves as it comes or goes.
    pub(super) fn header(&mut self, ui: &mut Ui<'_, Id>, window: Rect) -> f32 {
        let theme = self.theme.clone();
        let (gutter, width, named) = self.header_row(ui.backend);
        let page = Contents::of(ui, &Id::Region(Region::Header));
        let search = field_height(&theme, 1, false).max(glyph_size(ui.backend, &theme, None).1);
        let title = ui.words(TITLE, theme.title(theme.size.xl));
        let keyed = |id: &Id| match id {
            Id::Header(control) if self.head.has_keys => {
                let own = bound().find(|it| it.0 == *control);
                own.and_then(|it| it.1.mark())
            }
            _ => None,
        };
        let (mut ways, mut name, mut rest) = (Vec::new(), None, Vec::new());
        let mut field = None;
        for id in page.ids() {
            let own = |size| Part::sized(id.clone(), size).shrink(0.0);
            match id {
                Id::Header(InHeader::Home) | Id::Region(Region::NotUpdating) => {
                    name = Some(own((named, search.max(title.height))));
                }
                &FIELD => {
                    let least = Part::sized(FIELD, (0.0, search));
                    field = Some(least.flex_share(1.0).min_width(theme.em(SEARCH)));
                }
                id => {
                    let part = own(glyph_size(ui.backend, &theme, keyed(id).as_deref()));
                    if is_way(id) { &mut ways } else { &mut rest }.push(part);
                }
            }
        }
        let is_field = field.is_some();
        let ways = (!ways.is_empty()).then(|| Part::row().gap(theme.space.xs3).with(ways));
        let rest = Part::row().gap(theme.space.xs2).justify_end().with(rest);
        // Beside the field, which takes what room there is, they need none; else they stand at the row's end, or on the next.
        let rest = if is_field {
            rest.shrink(0.0)
        } else {
            rest.grow(1.0)
        };
        let least = if self.head.searches {
            self.head.high
        } else {
            search
        };
        let parts = Part::row()
            .wrap()
            .align_items(Align::Center)
            .gap(theme.space.xs)
            .row_gap(theme.space.xs2)
            .min_height(least)
            .with(ways)
            .with(name)
            .with(field)
            .with([rest]);
        let measures = &mut self.measures(ui, (width, f32::INFINITY));
        let places = self.laid(parts, &page, measures, width);
        if !self.head.searches {
            self.head.high = places.height();
        }
        let (left, top) = (window.left + gutter, window.top + theme.space.xs2);
        let line = top + places.height() + theme.space.xs2 + theme.width.thin;
        let line = Rect::new(
            window.left,
            line.round() - theme.width.thin,
            window.right,
            line.round(),
        );
        let own = Rect {
            bottom: line.bottom,
            ..window
        };
        // It lies beneath all that it has.
        ui.place(&Id::Region(Region::Header), own);
        for id in page.ids() {
            let Some(place) = places.get(id) else {
                continue;
            };
            let place = place.moved(left, top);
            match id {
                &FIELD => self.put(ui, id, place),
                Id::Header(InHeader::Home) => {
                    let at = place.corner();
                    let at = at.moved(0.0, (place.height() - title.height) / 2.0);
                    let place = Rect::sized(at, title.width.ceil(), title.height);
                    ui.place(id, place);
                    ui.backend.text(at, &title, None);
                    name_hint(ui, &theme, id, place);
                    if ui.is_marked(id) {
                        ring(ui, &theme, place);
                    }
                }
                Id::Region(_) => small_button(ui, &theme, Kind::Notice, id, place),
                Id::HeaderMenu => {
                    self.head.actions.show_menu(ui, &theme, id, place);
                    let hidden = self.head.actions.in_menu().iter();
                    let counted = hidden.map(|it| self.counted(&it.id)).sum();
                    count(ui, &theme, counted, place);
                }
                id => {
                    let icon = match id {
                        Id::Header(control) => icon(*control),
                        Id::ShowSearch => icon(InHeader::Search),
                        _ => Some(octicons::X),
                    };
                    let icon = icon.unwrap_or_default();
                    glyph_button(ui, &theme, id, (icon, keyed(id).as_deref()), place);
                    count(ui, &theme, self.counted(id), place);
                }
            }
        }
        ui.backend.fill(line, 0.0, theme.rule);
        line.bottom
    }

    /// How many a button of the header counts over its glyph.
    fn counted(&self, id: &Id) -> usize {
        let state = self.feed.state();
        match id {
            Id::Header(InHeader::Notices) => state.notices().len(),
            Id::Header(InHeader::Upload) => state.uploads_going(),
            _ => 0,
        }
    }
}
