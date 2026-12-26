//! The conditions of a filter as they are edited: a numbered row for each, what the service refused marked on it, and
//! the button for one more.

use super::dialog::{Inside, Part};
use super::{Id, Screen};
use crate::Feed;
use mikoshi_state::command::{Field, Refusal};
use mikoshi_state::filter::Purpose;
use mikoshi_state::focus::{InDialog, InFilter};
use native_components::glyph_button_size;
use native_interface::Kind as Does;
use native_surface::{Point, Rect};
use native_view::Ui;

/// What stands over the conditions, as the web client's legend.
fn legend(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Context => "Filter",
        Purpose::Search => "Conditions",
    }
}

/// What is said on a condition that the service refused, which a tool is told of its value.
const REFUSED: &str = "Refused";
/// What is said beside a time that is typed, where the machine's zone can't be read.
const IN_UTC: &str = "In UTC.";
/// How wide a value's field is at least, in em. Where there is less beside the rest, it has a row of its own.
const VALUE: f32 = 9.0;

/// The condition that a control is of.
fn condition(id: &Id) -> Option<usize> {
    match id {
        Id::Dialog(InDialog::Filter(
            InFilter::Field(index)
            | InFilter::Op(index)
            | InFilter::Value(index)
            | InFilter::Word(index, _)
            | InFilter::Remove(index),
        )) => Some(*index),
        _ => None,
    }
}

/// Whether a control is of the conditions.
pub(super) fn is_in_filter(id: &Id) -> bool {
    matches!(id, Id::Dialog(InDialog::Filter(_)))
}

/// Whether a control is a condition's operator.
pub(super) fn is_operator(id: &Id) -> bool {
    matches!(id, Id::Dialog(InDialog::Filter(InFilter::Op(_))))
}

/// What stands beside a check: one of the words that a value may be is that word alone, since its row has the number that a
/// tool is told in its name.
pub(super) fn label_of<'a>(id: &'a Id, name: &'a str) -> &'a str {
    match id {
        Id::Dialog(InDialog::Filter(InFilter::Word(_, word))) => word,
        _ => name,
    }
}

/// Whether a control takes a condition or a listed file away, which it is drawn as a mark for.
pub(super) fn removes(id: &Id) -> bool {
    matches!(
        id,
        Id::Dialog(InDialog::Filter(InFilter::Remove(_)) | InDialog::LeaveOut(_))
    )
}

impl<F: Feed> Screen<F> {
    /// Whether the service refused the condition at this place, and it is as it was then.
    fn is_refused(&self, index: usize) -> bool {
        let filter = self.feed.state().dialog().and_then(|it| it.filter());
        let draft = filter.and_then(|filter| filter.drafts().get(index));
        draft.is_some_and(|draft| draft.is_refused())
    }

    /// What is said on the condition at this place: that the service refused it, or what is wrong with its value once the
    /// person has been at that.
    pub(super) fn condition_problem(&self, index: usize) -> Option<String> {
        let problem = self.feed.state().problem(Field::Condition(index));
        let refused = || self.is_refused(index).then(|| REFUSED.to_owned());
        problem.or_else(refused)
    }

    /// How the value of the condition at this place is typed, where that can't be guessed.
    pub(super) fn condition_hint(&self, index: usize) -> Option<String> {
        let state = self.feed.state();
        let draft = state.dialog()?.filter()?.drafts().get(index)?;
        let zone = (state.lacks_zone() && draft.is_time()).then(|| IN_UTC.to_owned());
        draft.hint().or(zone)
    }

    /// Lays the conditions out under what is there.
    pub(super) fn conditions(
        &self,
        ui: &mut Ui<'_, Id>,
        inside: &mut Inside,
        ids: Vec<Id>,
        width: f32,
    ) {
        let theme = &self.theme;
        let filter = self.feed.state().dialog().and_then(|it| it.filter());
        let purpose = filter.map_or(Purpose::Search, |it| it.purpose());
        let legend = ui.words(legend(purpose), theme.notes());
        let place = Rect::sized(
            Point::new(0.0, inside.next(theme.space.xs)),
            legend.width,
            legend.height,
        );
        inside.add(place, Part::Said(legend));
        let (conditions, rest): (Vec<Id>, Vec<Id>) =
            ids.into_iter().partition(|id| condition(id).is_some());
        for own in conditions.chunk_by(|one, next| condition(one) == condition(next)) {
            let index = own.first().and_then(condition).unwrap_or_default();
            self.condition(ui, inside, (index, own), width);
        }
        for id in rest {
            let (wide, high) = self.size(ui, &id, width);
            let at = Point::new(0.0, inside.next(theme.space.xs2));
            inside.put(id, Rect::sized(at, wide, high));
        }
    }

    /// Lays one condition out: its number, and beside that as many of its controls in a line as have room, its value as
    /// wide as is left.
    fn condition(
        &self,
        ui: &mut Ui<'_, Id>,
        inside: &mut Inside,
        (index, own): (usize, &[Id]),
        width: f32,
    ) {
        let theme = &self.theme;
        let filter = self.feed.state().dialog().and_then(|it| it.filter());
        let number = ui.words(&format!("{}.", index + 1), theme.notes());
        let gap = theme.space.xs3;
        // Room for the bar that marks a refused one is there before, so that nothing moves as it comes.
        let first = theme.space.xs2 + number.width.ceil() + gap;
        let top = inside.next(theme.space.xs2);
        let room = (width - first).max(1.0);
        let is_field = |ui: &Ui<'_, Id>, id: &Id| {
            let kind = ui.control(id).map(|it| &it.kind);
            matches!(kind, Some(Does::Field { .. }))
        };
        let mut sizes: Vec<(f32, f32)> = Vec::new();
        for id in own {
            sizes.push(match id {
                id if removes(id) => glyph_button_size(ui, theme, None),
                id if is_field(ui, id) => (0.0, native_components::field_height(theme, 1, false)),
                id => self.size(ui, id, room),
            });
        }
        let last = sizes.last().map_or(0.0, |it| it.0);
        let around = sizes.iter().map(|it| it.0 + gap).sum::<f32>() - gap;
        if let Some(at) = own.iter().position(|id| is_field(ui, id)) {
            let beside = room - around;
            // Beside its Remove alone, on a row of its own.
            let below = room - last - gap;
            sizes[at].0 = if beside >= theme.em(VALUE) {
                beside
            } else {
                below
            }
            .floor()
            .max(1.0);
        }
        let body = Rect::new(first, top, width, top);
        let (places, bottom) = native_components::flow(body, (gap, gap), sizes);
        let line = places.first().map_or(number.height, Rect::height);
        let at = Point::new(
            theme.space.xs2,
            top + ((line - number.height) / 2.0).round(),
        );
        let place = Rect::sized(at, number.width, number.height);
        inside.add(place, Part::Said(number));
        for (id, place) in own.iter().zip(places) {
            inside.put(id.clone(), place);
        }
        inside.grow(bottom);
        // Its button says so to a tool alone.
        let is_only = filter.is_some_and(|it| !it.can_remove());
        let only = is_only.then(|| Refusal::OnlyCondition.to_string());
        let hints: Vec<String> = self.condition_hint(index).into_iter().chain(only).collect();
        let problem = self.condition_problem(index);
        let is_wrong = problem.is_some();
        let hints = hints.into_iter().map(|it| (it, theme.muted));
        let problem = problem.map(|it| (it, theme.danger.ink));
        for (said, ink) in hints.chain(problem) {
            let words = self.lines(ui, &said, theme.small(ink), room);
            let at = Point::new(first, inside.next(gap));
            let place = Rect::sized(at, words.width.ceil(), words.height);
            inside.add(place, Part::Said(words));
        }
        if is_wrong {
            let bar = Rect::new(0.0, top, theme.width.thick, inside.next(0.0));
            inside.add(bar, Part::Bar);
        }
    }
}
