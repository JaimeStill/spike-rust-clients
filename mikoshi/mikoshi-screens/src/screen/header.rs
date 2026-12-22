//! The header, across the top: the web client's controls in its order, each a glyph with its key, around the search.

use super::{Id, Screen, TITLE, WIDE};
use crate::Feed;
use mikoshi_state::focus::{BINDINGS, Binding, InHeader};
use native_components::glyph::octicons;
use native_components::{Theme, field_height, glyph_button, glyph_button_size};
use native_toolkit::{Point, Rect, Segment, Style, Ui};

/// The icon of each control that has one.
fn icon(control: InHeader) -> Option<&'static [Segment]> {
    Some(match control {
        InHeader::Contexts => octicons::SIDEBAR,
        InHeader::Back => octicons::ARROW_LEFT,
        InHeader::Forward => octicons::ARROW_RIGHT,
        InHeader::Search => return None,
        InHeader::Upload => octicons::UPLOAD,
        InHeader::Notices => octicons::BELL,
        InHeader::Signals => octicons::PULSE,
        InHeader::Help => octicons::QUESTION,
        InHeader::Settings => octicons::GEAR,
    })
}

/// One of the header's buttons: its glyph, its key where that is a character, which stands beside it, and how large
/// it is. A key of several names is in the hint.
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
    /// beside the title.
    pub(super) fn header(&mut self, ui: &mut Ui<'_, Id>, window: Rect) -> f32 {
        let theme = self.theme.clone();
        let search_id = Id::Header(InHeader::Search);
        let is_wide = window.width() >= WIDE;
        let gutter = if is_wide {
            theme.space.s
        } else {
            theme.space.xs
        };
        let inside = window.inset(gutter, theme.space.xs2);
        let (gap, close) = (theme.space.xs, theme.space.xs2);
        let title = ui.words(TITLE, theme.title(theme.size.xl));
        let mut all: Vec<Button> = Vec::new();
        for binding in BINDINGS {
            if let Some(icon) = icon(binding.control) {
                let key = binding.character.map(|_| binding.key());
                let size = glyph_button_size(ui, &theme, key.as_deref());
                all.push(Button {
                    control: binding.control,
                    icon,
                    key,
                    size,
                });
            }
        }
        // What stands before the search in the page's one order stands before the title.
        let before = |it: &Binding| it.control != InHeader::Search;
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
        for (index, each) in ways.iter().enumerate() {
            let is_last = index + 1 == ways.len();
            let place = row.next(each.size, if is_last { gap } else { theme.space.xs3 });
            self.glyph(ui, &theme, each, place);
        }
        if row.left + title.width.ceil() > inside.right {
            row.top += row.height + close;
            row.left = inside.left;
        }
        let name = row.next((title.width.ceil(), title.height), gap);
        ui.backend.text(name.corner(), &title, None);
        let least = theme.em(10.0);
        let is_one_row = is_wide && inside.right - row.left - wide - gap >= least;
        if is_one_row {
            let place = Rect::sized(
                Point::new(row.left, row.top + ((row.height - search) / 2.0).round()),
                inside.right - wide - gap - row.left,
                search,
            );
            self.put(ui, &search_id, place);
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
            let place = row.next(each.size, close);
            self.glyph(ui, &theme, each, place);
        }
        let mut bottom = row.top + row.height;
        if !is_one_row {
            let at = Point::new(inside.left, bottom + close);
            let place = Rect::sized(at, inside.width(), search);
            self.put(ui, &search_id, place);
            bottom = place.bottom;
        }
        let line = (bottom + theme.space.xs2 + theme.width.thin).round();
        let line = Rect::new(window.left, line - theme.width.thin, window.right, line);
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
        let count = self.feed.state().notices().len();
        if *control != InHeader::Notices || count == 0 {
            return;
        }
        let size = theme.size.xs;
        let line = (size * theme.leading.ui).round();
        let style = Style {
            size,
            line,
            ..theme.words(theme.accent.on)
        };
        let words = ui.words(&count.to_string(), style);
        let wide = (words.width + 2.0 * theme.space.xs3).max(line).ceil();
        let pill = Rect::sized(Point::new(place.right - wide, place.top), wide, line);
        ui.backend.fill(pill, line / 2.0, theme.accent.solid);
        let at = Point::new(pill.center().x - words.width / 2.0, pill.top);
        ui.backend.text(at, &words, None);
    }
}
