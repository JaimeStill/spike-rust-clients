//! The rules of a low window with the largest text, where a page has the least room: that whatever Tab comes to shows
//! whole, or as much as it has room for, and that nothing lies over what a person presses or reads ([`overlaps`] says what
//! it can't see).
//!
//! It is one corner, a phone's width with its keyboard up, and no matrix: a fault of room shows there first.

use super::{Driver, Look, Mark, Open, PATIENCE, Seen, Watched, focus, is_shown_by, unplaced};
use native_frame::App;
use native_interaction::Part;
use native_interface::Kind;
use native_surface::Rect;
use native_view::Page;
use std::collections::BTreeMap;
use std::fmt::Debug;

/// The window.
const LOW: (f32, f32) = (390.0, 500.0);
/// How much may be cut from a control's top, in points, and how much two that touch may share: what an edge between two
/// pixels takes.
const LEAST: (f32, f32) = (0.5, 1.0);
/// How high a view is that may have too little room for a control, in points: two lines of the largest text. In a lower one
/// nothing is excused.
const FLOOR: f32 = 70.0;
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
    settle(&mut window);
    let (mut looked, mut faults) = (0, BTreeMap::new());
    let over = |window: &D, when: &str, faults: &mut BTreeMap<String, String>| {
        for (fault, how) in overlaps(window) {
            faults
                .entry(fault)
                .or_insert_with(|| format!("{when}: {how}"));
        }
    };
    over(&window, "it opened", &mut faults);
    for lost in unplaced(&window) {
        let how = "it opened: a tool is told of it, and not where".to_owned();
        faults.insert(format!("{lost} has no place"), how);
    }
    for back in [false, true] {
        let stops = window.used().stops();
        for _ in 0..stops {
            window.tab(back);
            settle(&mut window);
            let now = focus(&window, "Tab");
            looked += 1;
            let when = format!("{} to {now:?}", if back { "back" } else { "forward" });
            if let Err(why) = shows_whole(&window, &now) {
                let said = format!("{when}: {why}");
                faults.entry(format!("{now:?} is cut")).or_insert(said);
            }
            over(&window, &when, &mut faults);
        }
    }
    (looked, faults)
}

/// Shows frames until the window rests, or, where something in it moves for as long as it shows, until so many in a row
/// have placed everything alike. That it rests where it should is for the other rules.
fn settle<D: Driver<A>, A: App<Id: Debug>>(window: &mut D) {
    /// How many.
    const STILL: usize = 20;
    window.frame();
    let mut still = 0;
    for _ in 0..PATIENCE {
        if window.is_resting() || still == STILL {
            return;
        }
        let places = |window: &D| {
            let places = window.app().drawn.iter();
            places.map(|it| (it.rect, it.shown)).collect::<Vec<_>>()
        };
        let before = places(window);
        window.frame();
        still = if places(window) == before {
            still + 1
        } else {
            0
        };
    }
    panic!("low: it still moves after {PATIENCE} frames");
}

/// Whether all of a control shows, or of one that is higher than what scrolls it, its start, on most of that, and all of its
/// width. One that isn't whole and that nothing scrolls has a part that a person can't come to. Of a choice it is the option that has the focus.
///
/// Of a region that scrolls it takes the place that the page gives it. Where that is only the part that shows, a strip too
/// low to read passes for the whole.
///
/// # Errors
///
/// Where it is, if it is cut.
pub fn shows_whole<A: App<Id: Debug>>(window: &impl Driver<A>, id: &A::Id) -> Result<(), String> {
    let app = window.app();
    let page = window.used();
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
    let pieces = app
        .wholes(id)
        .filter(|it| it.shown.width() > 0.0 && it.shown.height() > 0.0);
    let pieces: Vec<_> = pieces.collect();
    let Some(shows) = pieces.iter().map(|it| it.shown).reduce(Rect::join) else {
        return Err(format!("nothing of it shows, at {own:?}"));
    };
    let view = view_of(app, &page, id).map_err(|why| format!("{why}: {shows:?} of {own:?}"))?;
    // Its height is what has no room, and no reason to cut its sides.
    let is_across = pieces.iter().all(|it| {
        it.shown.left - it.rect.left < LEAST.0 && it.rect.right - it.shown.right < LEAST.0
    });
    let is_filling = view.height() >= FLOOR
        && own.height() + AROUND > view.height()
        && is_across
        && (shows.top - own.top).abs() < LEAST.0
        && shows.height() > view.height() * (1.0 - REST);
    is_filling
        .then_some(())
        .ok_or_else(|| format!("{shows:?} of {own:?} shows in {view:?}"))
}

/// Where the list that scrolls a control shows it. Two regions that one list shows, one under the other, are one view.
///
/// Of two that share a list a page may place the whole, in view or not, so there only [`FLOOR`] speaks.
///
/// # Errors
///
/// Why there is none: nothing scrolls the control, or the region is cut itself, by what is around it, and a person has to
/// have all of what little there is.
fn view_of<A: App>(
    app: &Watched<A>,
    page: &Page<'_, A::Id, A::Command>,
    id: &A::Id,
) -> Result<Rect, &'static str> {
    const UNSCROLLED: &str = "nothing scrolls it";
    let (around, lists) = page.reach(id);
    let mut regions = around.iter().rev().filter(|it| *it != id);
    let Some(region) = regions.find(|it| is_shown_by(page, it, &lists)) else {
        return Err(UNSCROLLED);
    };
    let list = lists
        .iter()
        .find(|it| is_shown_by(page, region, &[**it]))
        .ok_or(UNSCROLLED)?;
    let ids = page.ids().into_iter().map(|(_, id)| id);
    let shown_by_it: Vec<_> = ids.filter(|id| is_shown_by(page, id, &[*list])).collect();
    let drawn: Vec<_> = shown_by_it.iter().flat_map(|id| app.wholes(id)).collect();
    let is_whole = |it: &&Seen<A::Id>| {
        it.rect.height() - it.shown.height() < LEAST.0
            && it.rect.width() - it.shown.width() < LEAST.0
    };
    if shown_by_it.len() == 1 && !drawn.iter().all(is_whole) {
        return Err("what scrolls it is cut itself");
    }
    let shown = drawn.iter().map(|it| it.shown);
    shown
        .reduce(Rect::join)
        .ok_or("what scrolls it isn't drawn")
}

/// Something that is drawn, with what the rule against overlap asks of it.
struct Place<'a, I> {
    it: &'a Seen<I>,
    /// The regions around it, the innermost last.
    around: Vec<I>,
    /// Whether it can be pressed.
    is_pressed: bool,
}

impl<I: PartialEq> Place<'_, I> {
    /// Whether it is a fault where this lies over that one, which was drawn before it. `texts` are what is painted.
    fn is_kept_off(&self, under: &Self, texts: &[Rect]) -> bool {
        let (own, its) = (&self.it.id, &under.it.id);
        if own == its || self.around.contains(its) || under.around.contains(own) {
            return false;
        }
        let is_beside = self.around.last().is_some() && self.around.last() == under.around.last();
        let is_one = is(&self.it.rect, &under.it.rect);
        if is_one && !self.is_pressed && !under.is_pressed {
            // One place with two names, as a heading and the path that it says, or two texts laid into it.
            return is_beside && two_lie_in(&self.it.shown, texts);
        }
        // Within it, and with no words of it partly under this, which what it says itself never reaches out of.
        let own = &self.it.shown;
        let crosses = |text: &Rect| {
            let is_out = own.left - text.left > LEAST.1
                || own.top - text.top > LEAST.1
                || text.right - own.right > LEAST.1
                || text.bottom - own.bottom > LEAST.1;
            is_out && is_over(own, text)
        };
        let is_within = own.cut(&under.it.shown) == *own && !texts.iter().any(crosses);
        // What scrolls with a region, such as its heading, and a box's own buttons, may be declared beside it and lie on it.
        let is_in_it = !under.is_pressed && is_within;
        // What is in no region, such as the notices, floats over the page, but for what can be pressed there.
        let is_apart = self.around.is_empty() && !self.is_pressed;
        (under.is_pressed && !is_apart) || (is_beside && !is_in_it)
    }
}

/// Whether two of these texts lie in a place, one over the other.
fn two_lie_in(place: &Rect, texts: &[Rect]) -> bool {
    let own: Vec<_> = texts.iter().filter(|it| place.cut(it) == **it).collect();
    own.iter()
        .enumerate()
        .any(|(at, one)| own[..at].iter().any(|other| is_over(one, other)))
}

/// Whether two places share more than an edge.
fn is_over(one: &Rect, other: &Rect) -> bool {
    let both = one.cut(other);
    both.width() > LEAST.1 && both.height() > LEAST.1
}

/// What is drawn over something else, each pair with where they are: anything over what can be pressed, wherever the two
/// are, anything over what stands beside it in one region, and a button's fill over a text, a glyph or a picture. What a dialog
/// covers isn't looked at.
///
/// It looks once, at what is drawn as it is called, which [`keep_low`](super::keep_low) does at each stop at rest: what lies
/// over something only while it moves, or scrolled to where no stop brings it, isn't seen. Among what it doesn't see besides:
///
/// - What is painted without a place of its own, over a control or over words.
/// - What a control hides where its fill isn't opaque, or isn't exactly its place.
/// - What lies over words, or over anything inert, of another region, but for a button with a fill of its own.
/// - What can be pressed and paints no fill, such as a link, over words that it hides none of.
/// - What stands within something inert that is declared beside it, as a box's own buttons, or a heading that scrolls with a
///   text: only words that reach out from under it tell that it's misplaced.
/// - What is inert and in no region, over the page, as the notices are.
/// - Two things in one region that can't be pressed, each in exactly the other's place, with no two texts there that lie over each other whole within it.
/// - What an open list or a hint lies over, which is their purpose.
pub fn overlaps<A: App<Id: Debug>>(window: &impl Driver<A>) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let app = window.app();
    let page = window.used();
    let seen = app.drawn.iter().filter(|it| it.part != Part::List);
    let seen = seen.filter(|it| !page.covers(&it.id));
    let places = seen.map(|it| {
        let (mut around, _) = page.reach(&it.id);
        // A row's own id isn't among them, and a region's is.
        around.retain(|region| *region != it.id);
        let control = page.find(&it.id);
        Place {
            it,
            around,
            is_pressed: control.is_some_and(|it| !matches!(it.kind, Kind::Inert)),
        }
    });
    let places: Vec<_> = places.collect();
    let texts = open_marks(app).iter().filter_map(|mark| match mark {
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
        if over.is_pressed && over.it.part == Part::Whole {
            for what in hidden(app, &over.it.shown) {
                found.insert(
                    format!("{:?} hides {what}", over.it.id),
                    format!("under {:?}", over.it.shown),
                );
            }
        }
    }
    found
}

/// Whether two places are the same, but for an edge.
fn is(one: &Rect, other: &Rect) -> bool {
    let sides = |it: &Rect| [it.left, it.top, it.right, it.bottom];
    let mut sides = sides(one).into_iter().zip(sides(other));
    sides.all(|(one, other)| (one - other).abs() < LEAST.1)
}

/// What was painted since the last fill of the whole window: a dialog's takes the page away.
fn open_marks<A: App>(app: &Watched<A>) -> &[Mark] {
    let is_all = |mark: &Mark| matches!(mark, Mark::Fill(rect, _) if is(rect, &app.window));
    let since = app.marks.iter().rposition(is_all).unwrap_or_default();
    app.marks.get(since..).unwrap_or_default()
}

/// What the fill of a control here was painted over.
fn hidden<A: App>(app: &Watched<A>, own: &Rect) -> Vec<String> {
    let marks = open_marks(app);
    let is_it = |mark: &Mark| matches!(mark, Mark::Fill(rect, color) if color.parts()[3] == u8::MAX && is(rect, own));
    let filled = marks.iter().rposition(is_it).unwrap_or_default();
    let marks = marks.iter().take(filled);
    let under = marks.filter_map(|mark| {
        let (what, rect, clip) = match mark {
            Mark::Text(text) => (format!("{:?}", text.text), text.rect, text.clip),
            Mark::Path(path, _, clip) => ("a glyph".to_owned(), path.bounds()?, *clip),
            Mark::Picture(rect, clip) => ("a picture".to_owned(), *rect, *clip),
            Mark::Fill(..) | Mark::Edge(..) => return None,
        };
        is_over(&rect.cut(&clip), own).then_some(what)
    });
    under.collect()
}
