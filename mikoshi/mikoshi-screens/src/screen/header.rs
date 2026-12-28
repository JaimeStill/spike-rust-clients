//! The header, across the top: the web client's controls in its order, each a glyph with its key, around the search.

use super::controls::count;
use super::page::NOT_UPDATING;
use super::{Id, Region, Screen, TITLE};
use crate::Feed;
use mikoshi_state::focus::{BINDINGS, Binding, Bound, InHeader};
use native_components::glyph::octicons;
use native_components::layout::Breadth;
use native_components::{
    Kind, Theme, field_height, glyph_button, glyph_button_size, name_hint, ring, small_button,
    small_button_width,
};
use native_surface::{Point, Rect, Segment};
use native_view::Ui;

/// The icon of each control that has one.
fn icon(control: InHeader) -> Option<&'static [Segment]> {
    Some(match control {
        InHeader::Contexts => octicons::SIDEBAR,
        InHeader::Back => octicons::ARROW_LEFT,
        InHeader::Forward => octicons::ARROW_RIGHT,
        InHeader::Search | InHeader::Home => return None,
        InHeader::Chats => octicons::CHATS,
        InHeader::Upload => octicons::UPLOAD,
        InHeader::Notices => octicons::BELL,
        InHeader::Signals => octicons::PULSE,
        InHeader::Help => octicons::QUESTION,
        InHeader::Settings => octicons::GEAR,
    })
}

/// One of the header's buttons: its glyph, the [key](Binding::mark) that stands beside it, if one does, and how large it is.
/// Other keys are in the hint.
struct Button {
    control: InHeader,
    icon: &'static [Segment],
    key: Option<String>,
    size: (f32, f32),
}

/// A row of the header being filled: where the next thing goes, and how high the row is.
struct Row {
    top: f32,
    left: f32,
    height: f32,
}

impl Row {
    /// The next place this large, in the middle of the row.
    fn next(&mut self, size: (f32, f32), gap: f32) -> Rect {
        let top = self.top + ((self.height - size.1) / 2.0).round();
        let place = Rect::sized(Point::new(self.left, top), size.0, size.1);
        self.left = place.right + gap;
        place
    }
}

impl<F: Feed> Screen<F> {
    /// Shows the header, and returns its bottom. In a wide window it is one row, the search as wide as there is
    /// room; in a narrow one the search has a row of its own below, and the actions theirs where they don't fit
    /// beside the title. While what shows isn't kept up to date that is said in the title's place, as messengers say there
    /// that they connect: it always shows, and the header keeps room for either, so nothing moves as it comes or goes.
    pub(super) fn header(&mut self, ui: &mut Ui<'_, Id>, window: Rect) -> f32 {
        let theme = self.theme.clone();
        let search_id = Id::Header(InHeader::Search);
        let is_wide = Breadth::of(window.width()) == Breadth::Wide;
        let gutter = if is_wide {
            theme.space.s
        } else {
            theme.space.xs
        };
        let inside = window.inset(gutter, theme.space.xs2);
        let (gap, close) = (theme.space.xs, theme.space.xs2);
        let title = ui.words(TITLE, theme.title(theme.size.xl));
        // Small enough to stand where the title does, so that this makes room for nothing more.
        let sign = small_button_width(ui, &theme, NOT_UPDATING);
        let named = title.width.ceil().max(sign);
        let mut all: Vec<Button> = Vec::new();
        for binding in BINDINGS {
            let Some(control) = binding.does.in_header() else {
                continue;
            };
            let is_there = ui.control(&Id::Header(control)).is_some();
            if let Some(icon) = icon(control).filter(|_| is_there) {
                let key = binding.mark();
                let size = glyph_button_size(ui, &theme, key.as_deref());
                all.push(Button {
                    control,
                    icon,
                    key,
                    size,
                });
            }
        }
        // What stands before the app's name in the page's one order stands before it here.
        let before = |it: &Binding| it.does != Bound::Header(InHeader::Home);
        let (ways, actions) = all.split_at(BINDINGS.iter().take_while(|it| before(it)).count());
        let wide = actions.iter().map(|it| it.size.0).sum::<f32>();
        let wide = wide + close * actions.len().saturating_sub(1) as f32;
        let high = all.iter().map(|it| it.size.1).fold(0.0, f32::max);
        let search = field_height(&theme, 1, false).max(high);

        let mut row = Row {
            top: inside.top,
            left: inside.left,
            height: if is_wide { search } else { high }.max(title.height),
        };
        // What shows is drawn once the header's own height is known, for the header lies beneath all of it.
        let mut buttons = Vec::with_capacity(all.len());
        for (index, each) in ways.iter().enumerate() {
            let is_last = index + 1 == ways.len();
            let place = row.next(each.size, if is_last { gap } else { theme.space.xs3 });
            buttons.push((each, place));
        }
        if row.left + named > inside.right {
            row.top += row.height + close;
            row.left = inside.left;
        }
        let name = row.next((named, high.max(title.height)), gap);
        let least = theme.em(10.0);
        let is_one_row = is_wide && inside.right - row.left - wide - gap >= least;
        let mut search_place = None;
        if is_one_row {
            search_place = Some(Rect::sized(
                Point::new(row.left, row.top + ((row.height - search) / 2.0).round()),
                inside.right - wide - gap - row.left,
                search,
            ));
        }
        if inside.right - wide >= row.left {
            row.left = inside.right - wide;
        } else {
            row = Row {
                top: row.top + row.height + close,
                left: inside.left,
                height: high,
            };
        }
        for each in actions {
            if row.left + each.size.0 > inside.right + 0.5 && row.left > inside.left {
                row.top += high + close;
                row.left = inside.left;
            }
            buttons.push((each, row.next(each.size, close)));
        }
        let mut bottom = row.top + row.height;
        let search_place = search_place.unwrap_or_else(|| {
            let at = Point::new(inside.left, bottom + close);
            let place = Rect::sized(at, inside.width(), search);
            bottom = place.bottom;
            place
        });
        let line = (bottom + theme.space.xs2 + theme.width.thin).round();
        let line = Rect::new(window.left, line - theme.width.thin, window.right, line);
        let own = Rect {
            bottom: line.bottom,
            ..window
        };
        ui.place(&Id::Region(Region::Header), own);
        for (each, place) in buttons {
            self.glyph(ui, &theme, each, place);
        }
        let not_updating = Id::Region(Region::NotUpdating);
        if ui.control(&not_updating).is_some() {
            small_button(ui, &theme, Kind::Notice, &not_updating, name);
        } else {
            let home = Id::Header(InHeader::Home);
            let at = Point::new(name.left, name.center().y - title.height / 2.0);
            let place = Rect::sized(at, title.width.ceil(), title.height);
            ui.place(&home, place);
            ui.backend.text(at, &title, None);
            name_hint(ui, &theme, &home, place);
            if ui.is_marked(&home) {
                ring(ui, &theme, place);
            }
        }
        self.put(ui, &search_id, search_place);
        ui.backend.fill(line, 0.0, theme.rule);
        line.bottom
    }

    /// Shows one of the header's buttons, with what it counts over its glyph.
    fn glyph(
        &mut self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        Button {
            control, icon, key, ..
        }: &Button,
        place: Rect,
    ) {
        let id = Id::Header(*control);
        glyph_button(ui, theme, &id, (icon, key.as_deref()), place);
        let state = self.feed.state();
        let counted = match control {
            InHeader::Notices => state.notices().len(),
            InHeader::Upload => state.uploads_going(),
            _ => 0,
        };
        count(ui, theme, counted, place);
    }
}
