//! What a person can do with one thing, side by side: each action with its icon and its word while there is room, and in a menu
//! what has none.
//!
//! Whoever lists the actions says which there are, in order, and nothing of how they show. [`Actions`] alone decides that, from
//! the room there is and by measuring the words, so that no width is written down anywhere, and every bar gives way alike.

use crate::button::{Kind as Look, action_button, action_size};
use crate::glyph::octicons;
use crate::layout::{Align, Part};
use crate::select::{gone, popup_around};
use crate::{Theme, glyph};
use native_interface::aria::NodeId;
use native_interface::{SelectOption, node_id};
use native_surface::{Backend, Job, Laid, Point, Rect, Segment};
use native_view::{Offer, Opened, Painter, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// The room that the name of the thing keeps beside actions with words, in em: a file's of some 48 letters takes no more than three
/// lines there. How long the name at hand is changes nothing, or the actions would move from one file to the next.
const NAME: f32 = 13.5;
/// The same beside icons alone. Where the fewest of them leave it less, they have a line of their own beneath it.
const LEAST: f32 = 11.0;

/// One thing a person can do.
#[derive(Clone, Debug, PartialEq)]
pub struct Action<I> {
    /// The control that does it.
    pub id: I,
    /// What it is called: the name of that control.
    pub name: String,
    /// What else it may come to say in its place, as a download says that it can be stopped. There is room for the widest, so
    /// that nothing beside it moves.
    pub others: Vec<String>,
    /// Its icon.
    pub icon: &'static [Segment],
    /// Whether it destroys something. Such a one stands last, and by itself.
    pub destroys: bool,
}

impl<I: Hash> Action<I> {
    /// It as an option of the menu, which `sends` this.
    pub fn option<C>(&self, sends: C) -> SelectOption<C> {
        SelectOption {
            id: Some(self.option_id()),
            ..SelectOption::new(self.name.clone(), sends)
        }
    }

    /// What tells it from the others in the menu. One that does another thing by now, and says so, is another there: a press on
    /// a word does what that word said.
    fn option_id(&self) -> NodeId {
        node_id(&(&self.id, &self.name))
    }
}

/// The actions on one thing as they show in a room.
///
/// What gives way, in this order: the words of all but the main one, which is the first; the last actions, which go into a menu
/// of two at least; and the word of the main one. The first few never go into the menu, as many as whoever lists them says. So
/// more room never shows fewer of them, but where they come from a line of their own beneath the name to stand beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Actions<I> {
    all: Vec<Action<I>>,
    /// How wide each is with its word, and how wide and high each is without.
    worded: Vec<f32>,
    plain: (f32, f32),
    form: Form,
    /// Whether the first is what most people come for, and looks so.
    has_main: bool,
    /// Whether they stand on a line of their own beneath the name.
    is_beneath: bool,
}

/// Which of the actions show, the first ones, and which of those have their words, the first of them again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Form {
    shown: usize,
    worded: usize,
}

/// Every form that so many actions have, of which the first few always show, and which `has_words` at the most, each narrower
/// than the one before.
fn forms(count: usize, always: usize, has_words: bool) -> impl Iterator<Item = Form> {
    let always = always.min(count);
    let (all, main) = if has_words {
        (count, always.min(1))
    } else {
        (0, 0)
    };
    let of = |shown, worded| Form { shown, worded };
    // A menu has the room of one action, and holds two at least.
    let with_menu = count.checked_sub(2).filter(|most| *most >= always);
    let fewer = with_menu.map(|most| (always..=most).rev());
    let fewer = fewer.into_iter().flatten().map(move |it| of(it, main));
    let least = if with_menu.is_some() { always } else { count };
    [of(count, all), of(count, main)]
        .into_iter()
        .chain(fewer)
        .chain([of(least, 0)])
}

/// How far what stands in a bar is from the next, and how much farther what destroys is from the rest.
fn gaps(theme: &Theme) -> (f32, f32) {
    (theme.space.xs2, theme.space.s)
}

/// None at all.
impl<I> Default for Actions<I> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            worded: Vec::new(),
            plain: (0.0, 0.0),
            form: Form {
                shown: 0,
                worded: 0,
            },
            has_main: false,
            is_beneath: false,
        }
    }
}

impl<I: Clone + PartialEq + Hash> Actions<I> {
    /// These, in their order, in a bar this wide with the name of what they are on. So many of the first ones `always` show, and
    /// the very first of those is the main one, which keeps its word the longest.
    pub fn with_name(
        backend: &mut dyn Backend,
        theme: &Theme,
        (all, always): (Vec<Action<I>>, usize),
        width: f32,
    ) -> Self {
        let left = width - gaps(theme).0;
        let room = |form: Form| {
            let name = if form.worded > 0 { NAME } else { LEAST };
            left - theme.em(name)
        };
        let own = Self::fitting(backend, theme, (all, always, true), room);
        if left - own.width(theme) >= theme.em(LEAST) {
            return own;
        }
        Self {
            is_beneath: true,
            ..Self::fit(backend, theme, (own.all, always), width)
        }
    }

    /// The same where they have so much `room` for themselves, as what else stands in the bar leaves it.
    pub fn fit(
        backend: &mut dyn Backend,
        theme: &Theme,
        (all, always): (Vec<Action<I>>, usize),
        room: f32,
    ) -> Self {
        Self::fitting(backend, theme, (all, always, true), |_| room)
    }

    /// The same where none has its word beside it, however much room there is, and none is the main one: a header's, which are
    /// known by their icons.
    pub fn icons(
        backend: &mut dyn Backend,
        theme: &Theme,
        (all, always): (Vec<Action<I>>, usize),
        room: f32,
    ) -> Self {
        Self::fitting(backend, theme, (all, always, false), |_| room)
    }

    fn fitting(
        backend: &mut dyn Backend,
        theme: &Theme,
        (all, always, has_words): (Vec<Action<I>>, usize, bool),
        room: impl Fn(Form) -> f32,
    ) -> Self {
        let plain = action_size(backend, theme, None);
        let worded = all.iter().map(|it| {
            let says = std::iter::once(&it.name).chain(&it.others);
            let wide = says.map(|it| action_size(backend, theme, Some(it)).0);
            wide.fold(0.0, f32::max)
        });
        let mut own = Self {
            worded: worded.collect(),
            plain,
            form: Form {
                shown: 0,
                worded: 0,
            },
            has_main: has_words && always > 0,
            is_beneath: false,
            all,
        };
        for form in forms(own.all.len(), always, has_words) {
            own.form = form;
            if own.width(theme) <= room(form) {
                break;
            }
        }
        own
    }

    /// How high each is.
    pub fn high(&self) -> f32 {
        self.plain.1
    }

    /// Whether they stand on a line of their own beneath the name, which has the whole width then.
    pub fn is_beneath(&self) -> bool {
        self.is_beneath
    }

    /// How wide all that shows is.
    pub fn width(&self, theme: &Theme) -> f32 {
        let (gap, apart) = gaps(theme);
        let shown = self.shown().iter().filter_map(|it| self.size(&it.id));
        let wide: f32 = shown.map(|it| it.0 + gap).sum();
        let has_apart = self.shown().last().is_some_and(|it| it.destroys);
        let apart = if has_apart { apart } else { 0.0 };
        let menu = if self.in_menu().is_empty() {
            0.0
        } else {
            self.plain.0 + gap
        };
        (wide + apart + menu - gap).max(0.0)
    }

    /// Those that show as themselves.
    pub fn shown(&self) -> &[Action<I>] {
        &self.all[..self.form.shown]
    }

    /// Those that are in the menu, which there is where there are any.
    pub fn in_menu(&self) -> &[Action<I>] {
        &self.all[self.form.shown..]
    }

    /// How wide and high one is that shows, or `None` where it doesn't.
    pub fn size(&self, id: &I) -> Option<(f32, f32)> {
        let at = self.shown().iter().position(|it| it.id == *id)?;
        let (wide, high) = self.plain;
        let has_word = at < self.form.worded;
        Some((if has_word { self.worded[at] } else { wide }, high))
    }

    /// The bar that they stand in, the `name` of what they are on at its left, or over them where [that is so](Self::is_beneath), and `more` for the button of their menu. Each has
    /// the same corner and the same order at every width.
    pub fn bar(&self, theme: &Theme, name: Option<Part<I>>, more: I) -> Part<I> {
        let (gap, apart) = gaps(theme);
        let mut bar = Part::row().gap(gap).align_items(Align::Start);
        let (over, name) = if self.is_beneath {
            (name, None)
        } else {
            (None, name)
        };
        bar = match name {
            // It breaks onto lines in the room that is kept for it, and never pushes the actions out.
            Some(name) => bar.with([name.flex_share(1.0).min_width(0.0)]),
            // Something else is beside the bar, and no gap is kept for a name.
            None => bar.justify_end(),
        };
        for action in self.shown() {
            // What destroys is by itself, a gap of the bar on either side of this.
            let apart = action
                .destroys
                .then(|| Part::row().width(apart - gap).shrink(0.0));
            let own = Part::sized(action.id.clone(), self.size(&action.id).unwrap_or_default());
            bar = bar.with(apart).with([own.shrink(0.0)]);
        }
        let has_menu = !self.in_menu().is_empty();
        let bar = bar.with(has_menu.then(|| Part::sized(more, self.plain).shrink(0.0)));
        match over {
            Some(name) => Part::column().gap(gap).with([name, bar]),
            None => bar,
        }
    }

    /// Shows one of those that show, in a place of its [size](Self::size).
    pub fn show(&self, ui: &mut Ui<'_, I>, theme: &Theme, id: &I, place: Rect) {
        let at = self.shown().iter().position(|it| it.id == *id);
        let Some((at, action)) = at.map(|at| (at, &self.all[at])) else {
            return;
        };
        let word = (at < self.form.worded).then_some(action.name.as_str());
        let look = if action.destroys {
            Look::Grave
        } else if at == 0 && self.has_main {
            Look::Primary
        } else {
            Look::Plain
        };
        action_button(ui, theme, (look, id), (action.icon, word), place);
    }

    /// Shows the button of the menu, and the menu while it is open.
    pub fn show_menu(&self, ui: &mut Ui<'_, I>, theme: &Theme, id: &I, place: Rect) {
        action_button(ui, theme, (Look::Plain, id), (octicons::KEBAB, None), place);
        let Some(opened) = ui.opened(id) else {
            return;
        };
        let rows = Rows::new(theme, &opened, &self.all);
        let widths = (0..opened.offers.len()).map(|index| rows.lay_out(ui.backend, index).width);
        let widest = widths.fold(0.0, f32::max).ceil() + 1.0 + rows.beside();
        let popup = popup_around(ui, theme, (place, true), widest, |width| {
            Box::new(Rows { width, ..rows })
        });
        ui.options(id, popup);
    }
}

/// The actions in the open menu.
struct Rows {
    theme: Theme,
    offers: Vec<Offer>,
    /// The icon of each, and whether it destroys. What isn't there any more has none.
    icons: Vec<Option<(&'static [Segment], bool)>>,
    active: Option<usize>,
    /// How wide each is.
    width: f32,
}

/// The icon of each offer, by the action that it is and not by its word, which two may have.
fn icons<I: Hash>(offers: &[Offer], all: &[Action<I>]) -> Vec<Option<(&'static [Segment], bool)>> {
    let of = |offer: &Offer| {
        let own = all.iter().find(|it| it.option_id() == offer.option.id());
        own.map(|it| (it.icon, it.destroys))
    };
    offers.iter().map(of).collect()
}

impl Rows {
    fn new<I: Hash>(theme: &Theme, opened: &Opened<'_, I>, all: &[Action<I>]) -> Self {
        Self {
            theme: theme.clone(),
            offers: opened.offers.to_vec(),
            icons: icons(opened.offers, all),
            active: opened.active,
            width: f32::INFINITY,
        }
    }

    /// The room beside the words: the icon, and the space around.
    fn beside(&self) -> f32 {
        let theme = &self.theme;
        2.0 * theme.space.xs2 + theme.size.m + theme.space.xs2
    }

    fn destroys(&self, index: usize) -> bool {
        self.icons[index].is_some_and(|it| it.1)
    }

    /// What an action is called, and under it why it can't be done now, broken to fit.
    fn lay_out(&self, backend: &mut dyn Backend, index: usize) -> Rc<Laid> {
        let (theme, option) = (&self.theme, &self.offers[index].option);
        let ink = match &option.refused {
            // Fainter it couldn't be read, and it says what the reason under it is about.
            Some(_) => theme.muted,
            None if self.destroys(index) => theme.danger.ink,
            None => theme.ink,
        };
        let mut job = Job::new(&*option.name, theme.control(ink));
        if let Some(why) = &option.refused {
            job.push(&format!("\n{why}"), theme.small(theme.muted));
        }
        job.width = (self.width - self.beside()).max(1.0);
        backend.lay(job)
    }
}

impl<I> Painter<I> for Rows {
    type Laid = Laid;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Laid>, f32) {
        let laid = self.lay_out(backend, index);
        let high = laid.height + 2.0 * (self.theme.space.xs2 + self.theme.width.thin);
        (laid, high.ceil())
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, rect: Rect, laid: &Laid) {
        let theme = &self.theme;
        let offer = &self.offers[index];
        let is_active = self.active == Some(index);
        // What can't be done now is gone to as the others are, and looks no more ready for that.
        let is_off = offer.is_gone || offer.option.refused.is_some();
        let ground = match (is_active, is_off) {
            (true, false) => theme.primary.solid,
            (true, true) => theme.bg.hover,
            (false, _) => theme.bg.base,
        };
        if is_active {
            ui.backend.fill(rect, 0.0, ground);
        }
        let ink = match (is_active, is_off) {
            (true, false) => Some(theme.primary.on),
            (_, true) if offer.is_gone => Some(theme.muted),
            _ => None,
        };
        if self.destroys(index) && index > 0 {
            let line = Rect::sized(rect.corner(), rect.width(), theme.width.thin);
            ui.backend.fill(line, 0.0, theme.rule);
        }
        let left = rect.left + theme.space.xs2;
        let top = rect.top + theme.space.xs2 + theme.width.thin;
        let size = theme.size.m;
        if let Some((icon, destroys)) = self.icons[index] {
            let own = match (is_off, destroys) {
                (true, _) => theme.muted,
                (false, true) => theme.danger.ink,
                (false, false) => theme.ink,
            };
            let line = theme.control(theme.ink).line;
            let at = Point::new(left, (top + (line - size) / 2.0).round());
            glyph(ui.backend, icon, at, size, ink.unwrap_or(own));
        }
        let at = Point::new(left + size + theme.space.xs2, top);
        ui.backend.text(at, laid, ink);
        if offer.is_gone {
            gone(ui, theme, (rect, at), laid, (ink, ground));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two actions may have one word, and one may say another by the time that the menu is drawn: then it is another there.
    #[test]
    fn each_row_of_the_menu_has_the_icon_of_its_own_action() {
        let of = |id: u8, icon, destroys| Action {
            id,
            name: "Remove".to_owned(),
            others: Vec::new(),
            icon,
            destroys,
        };
        let mut all = [of(1, octicons::PENCIL, false), of(2, octicons::TRASH, true)];
        let offers = all.each_ref().map(|it| Offer {
            option: it.option(()),
            is_gone: false,
        });
        let own = |icon, destroys| Some((icon, destroys));
        let (first, second) = (own(octicons::PENCIL, false), own(octicons::TRASH, true));
        assert_eq!(icons(&offers, &all), [first, second]);
        all[0].name = "Stop".to_owned();
        assert_eq!(icons(&offers, &all), [None, second]);
    }

    /// Each form is narrower than the one before and shows no more, so that the first that fits is the best that does, and a
    /// menu never holds a single action, nor the main one.
    #[test]
    fn what_shows_gives_way_step_by_step() {
        let of = |shown, worded| Form { shown, worded };
        let file: Vec<_> = forms(4, 1, true).collect();
        assert_eq!(file, [of(4, 4), of(4, 1), of(2, 1), of(1, 1), of(1, 0)]);
        let two: Vec<_> = forms(5, 2, true).collect();
        assert_eq!(two, [of(5, 5), of(5, 1), of(3, 1), of(2, 1), of(2, 0)]);
        let none: Vec<_> = forms(4, 0, true).collect();
        assert_eq!(none[..4], [of(4, 4), of(4, 0), of(2, 0), of(1, 0)]);
        assert_eq!(none.last(), Some(&of(0, 0)));
        let icons: Vec<_> = forms(5, 2, false).collect();
        assert_eq!(icons[1..4], [of(5, 0), of(3, 0), of(2, 0)]);
        let few = (0..8).flat_map(|it| [(it, 0), (it, 1), (it, 2)]);
        for (count, always, has_words) in
            few.flat_map(|(count, always)| [(count, always, true), (count, always, false)])
        {
            let all: Vec<_> = forms(count, always, has_words).collect();
            for pair in all.windows(2) {
                assert!(pair[1].shown <= pair[0].shown, "{count}: {pair:?}");
                assert!(pair[1].worded <= pair[0].worded, "{count}: {pair:?}");
            }
            for form in all {
                assert_ne!(count - form.shown, 1, "{count}: {form:?}");
                assert!(form.shown >= always.min(count), "{count}: {form:?}");
            }
        }
    }
}
