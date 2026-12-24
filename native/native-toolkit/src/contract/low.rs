//! The rules of a low window with the largest text, where a page has the least room: that whatever Tab comes to shows
//! whole, and that nothing lies over anything else.
//!
//! It is one corner, a phone's width with its keyboard up, and no matrix: a fault of room shows there first.

use super::{Driver, Look, Mark, Open, Seen, Watched, focus};
use crate::toolkit::Part;
use crate::{App, Page, Rect};
use native_controls::Kind;
use std::collections::BTreeMap;
use std::fmt::Debug;

/// The window.
const LOW: (f32, f32) = (390.0, 500.0);
/// How much may be cut from a control's top, in points, and how much two that touch may share: what an edge between two
/// pixels takes.
const LEAST: (f32, f32) = (0.5, 1.0);
/// How much space a view leaves around what it brings in, in points, over and under it: one that has no room with that is as one
/// that is higher than the view.
const AROUND: f32 = 8.0;
/// How much of a view a control that is higher than it may leave free: what a tree in it leaves beside itself, and the
/// space around what is brought into view, take less.
const REST: f32 = 0.25;

/// How many stops were looked at, and what is wrong there, each fault once, by a name that stays the same between runs, with where it was first seen.
///
/// Tab goes round both ways, since a view that scrolls brings a control in from above or from below.
pub fn faults<D: Driver<A>, A: App<Id: Debug>>(
    open: &Open<'_, A>,
) -> (usize, BTreeMap<String, String>) {
    let worn = Look {
        dark: false,
        large: true,
    };
    let mut window = D::open(LOW, Watched::new((open.app)(worn)));
    // As a person finds it, and not after so many frames: rows go on being measured, and move what is under them.
    window.frame();
    window.rest();
    let (mut looked, mut faults) = (0, BTreeMap::new());
    let over = |app: &Watched<A>, when: &str, faults: &mut BTreeMap<String, String>| {
        for (fault, how) in overlaps(app) {
            faults
                .entry(fault)
                .or_insert_with(|| format!("{when}: {how}"));
        }
    };
    over(window.app(), "it opened", &mut faults);
    for back in [false, true] {
        let stops = window.app().page().stops();
        for _ in 0..stops {
            window.tab(back);
            window.frame();
            window.rest();
            let now = focus(&window, "Tab");
            looked += 1;
            let when = format!("{} to {now:?}", if back { "back" } else { "forward" });
            if let Err(why) = shows_whole(window.app(), &now) {
                let said = format!("{when}: {why}");
                faults.entry(format!("{now:?} is cut")).or_insert(said);
            }
            over(window.app(), &when, &mut faults);
        }
    }
    (looked, faults)
}

/// Whether all of a control shows, or of one that is higher than what scrolls it, its start, on most of that. Of a choice
/// it is the option that has the focus.
///
/// # Errors
///
/// Where it is, if it is cut.
pub fn shows_whole<A: App<Id: Debug>>(app: &Watched<A>, id: &A::Id) -> Result<(), String> {
    let page = app.page();
    if let Some(Kind::Choice { chosen, .. }) = page.find(id).map(|it| it.kind) {
        let own = Part::Option(chosen.unwrap_or_default());
        if let Some(it) = app.drawn.iter().find(|it| it.id == *id && it.part == own) {
            let is_whole = it.rect.cut(&it.shown) == it.rect;
            return is_whole
                .then_some(())
                .ok_or_else(|| format!("its option is cut: {:?} of {:?}", it.shown, it.rect));
        }
    }
    let Some(own) = app.extent(id) else {
        return Err("it isn't drawn".to_owned());
    };
    if app.whole(id).is_some() {
        return Ok(());
    }
    // A link may stand on several lines, some of them out of view.
    let shows = app.wholes(id).map(|it| it.shown);
    let shows = shows.filter(|it| it.width() > 0.0 && it.height() > 0.0);
    let Some(shows) = shows.reduce(|all, it| all.join(it)) else {
        return Err(format!("nothing of it shows, at {own:?}"));
    };
    let view = view_of(app, &page, id);
    let is_filling = own.height() + AROUND > view.height()
        && (shows.top - own.top).abs() < LEAST.0
        && shows.height() > view.height() * (1.0 - REST);
    is_filling
        .then_some(())
        .ok_or_else(|| format!("{shows:?} of {own:?} shows in {view:?}"))
}

/// What shows of the region that scrolls a control, or the window where none does.
fn view_of<A: App>(app: &Watched<A>, page: &Page<'_, A::Id, A::Command>, id: &A::Id) -> Rect {
    let (around, lists) = page.reach(id);
    let mut regions = around.iter().rev().filter(|it| *it != id);
    let region = regions.find(|it| page.is_shown_by(it, &lists));
    let drawn = region.and_then(|region| app.drawn.iter().find(|it| it.id == *region));
    drawn.map_or(app.window, |it| it.shown)
}

/// Something that is drawn, with what the rule against overlap asks of it.
struct Place<'a, I> {
    it: &'a Seen<I>,
    /// The regions around it, the innermost last.
    around: Vec<I>,
    /// Whether it can be pressed.
    is_pressed: bool,
    /// Whether it is a region that scrolls what is in it.
    is_scroller: bool,
}

impl<I: PartialEq> Place<'_, I> {
    /// Whether it is a fault where this lies over that one, which was drawn before it. `texts` are what is painted.
    fn is_kept_off(&self, under: &Self, texts: &[Rect]) -> bool {
        let (own, its) = (&self.it.id, &under.it.id);
        if own == its || self.around.contains(its) || under.around.contains(own) {
            return false;
        }
        // What scrolls with a region's text, such as its heading, may be declared before the region, and lies on it.
        let is_on_it = under.is_scroller && under.it.shown.contains(self.it.shown.center());
        // A box around words and what can be done about them is declared beside those buttons. None of its words may lie
        // under one, which a button's own never reach out of.
        let own = &self.it.shown;
        let crosses = |text: &Rect| is_over(own, text) && text.cut(own) != *text;
        let is_in_it =
            !under.is_pressed && own.cut(&under.it.shown) == *own && !texts.iter().any(crosses);
        let is_beside = self.around.last().is_some() && self.around.last() == under.around.last();
        (self.is_pressed && under.is_pressed) || (is_beside && !is_on_it && !is_in_it)
    }
}

/// Whether two places share more than an edge.
fn is_over(one: &Rect, other: &Rect) -> bool {
    let both = one.cut(other);
    both.width() > LEAST.1 && both.height() > LEAST.1
}

/// What is drawn over something else, each pair with where they are: two that stand beside each other in one region, whatever they are, and two that
/// can be pressed, wherever they are. What isn't in a region, such as a dialog, may lie over the page.
pub fn overlaps<A: App<Id: Debug>>(app: &Watched<A>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let page = app.page();
    let seen = app.drawn.iter().filter(|it| it.part != Part::List);
    let seen = seen.filter(|it| !page.covers(&it.id));
    let places = seen.map(|it| {
        let (mut around, lists) = page.reach(&it.id);
        around.pop();
        let control = page.find(&it.id);
        Place {
            it,
            around,
            is_pressed: control.is_some_and(|it| !matches!(it.kind, Kind::Inert)),
            is_scroller: page.is_shown_by(&it.id, &lists),
        }
    });
    let places: Vec<_> = places.collect();
    let texts = app.marks.iter().filter_map(|mark| match mark {
        Mark::Text(text) => Some(text.rect.cut(&text.clip)),
        _ => None,
    });
    let texts: Vec<Rect> = texts.collect();
    for (at, over) in places.iter().enumerate() {
        for under in places[..at]
            .iter()
            .filter(|it| over.is_kept_off(it, &texts))
        {
            let (one, other) = (over.it, under.it);
            if is_over(&one.shown, &other.shown) {
                let said = format!("{:?} over {:?}", one.shown, other.shown);
                found.insert(format!("{:?} is over {:?}", one.id, other.id), said);
            }
        }
    }
    found
}
