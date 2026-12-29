//! A select: what is chosen on one line, and the list of its options over everything while it is open.
//!
//! What the keys and the pointer do, and which list is open, is the toolkit's ([`Popup`]).

use crate::field::{cut, cut_within, name_above};
use crate::glyph::octicons;
use crate::line::hint_words;
use crate::{Theme, field_height, glyph, look, ring};
use native_interface::{Kind, SelectOption};
use native_surface::{Backend, Color, Job, Laid, Line, Point, Rect};
use native_view::{GONE, Offer, Opened, Painter, Popup, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// How wide the list is at most, in em, so that a line of an option is easy to read.
const WIDEST: f32 = 40.0;

/// Where the name of a select shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// Above it, as a field's.
    Above,
    /// Before it on its line.
    Beside,
    /// Nowhere: only a tool is told it, so what stands around the select has to say what it is.
    Hidden,
}

/// How wide a select is that shows the name of every one of its options whole, with its name where that stands beside it, up to `most`.
pub fn select_width<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (most, label): (f32, Label),
) -> f32 {
    let Some(control) = ui.control(id) else {
        return 0.0;
    };
    let Kind::Select { options, .. } = &control.kind else {
        return 0.0;
    };
    let style = theme.control(theme.ink);
    let widths = options.iter().map(|it| it.shown().to_string());
    let widths = widths.map(|text| ui.words(&text, style.clone()).width);
    let widest = widths.fold(0.0, f32::max);
    let name = beside(ui, theme, &control.name, label)
        .map_or(0.0, |name| name.width.ceil() + theme.space.xs2);
    (name + widest.ceil() + 1.0 + around(theme)).min(most)
}

/// How wide and high a select is that is as wide as the name of what is chosen needs, with how that stands, in a place as
/// wide as this. `empty` is what it says where nothing is chosen.
pub fn select_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (width, label, empty): (f32, Label, &str),
) -> (f32, f32) {
    let Some(control) = ui.control(id) else {
        return (0.0, 0.0);
    };
    let Kind::Select { chosen, options } = &control.kind else {
        return (0.0, 0.0);
    };
    let name = beside(ui, theme, &control.name, label)
        .map_or(0.0, |name| name.width.ceil() + theme.space.xs2);
    let chosen = chosen.and_then(|chosen| options.get(chosen));
    let shown = chosen.map_or(empty.to_owned(), |it| it.shown().to_string());
    let needs = needs(ui, theme, &shown);
    let stands = stands(ui, theme, chosen).map_or(0.0, |it| it.width.ceil());
    let whole = if stands > 0.0 {
        name + needs + theme.space.xs2 + stands
    } else {
        name + needs
    };
    // Where it stands beneath, all the room there is is the select's to divide.
    // A layout puts each edge on a whole point, and only a width of whole points stays as it is by that.
    let wide = whole.ceil().min(width);
    (wide, select_height(ui, theme, id, (wide, label)))
}

/// How wide a select is that shows this whole.
fn needs<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, name: &str) -> f32 {
    ui.words(name, theme.control(theme.ink)).width.ceil() + 1.0 + around(theme)
}

/// How an option stands, in words of its own.
fn stands<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    option: Option<&SelectOption<()>>,
) -> Option<Rc<Laid>> {
    let state = option?.state.as_ref()?;
    Some(ui.words(state, theme.small(theme.muted)))
}

/// Divides the place of a select, without its name: how much of its width the select takes, and whether how the chosen
/// option stands is beneath it. That is beside it only where the option's name shows whole all the same.
fn divide<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    option: Option<&SelectOption<()>>,
    width: f32,
) -> (f32, bool) {
    let (Some(option), Some(stands)) = (option, stands(ui, theme, option)) else {
        return (width, false);
    };
    let needs = needs(ui, theme, &option.shown().to_string());
    // A place that was moved is as wide as before but for a rounding.
    let is_beneath = needs + theme.space.xs2 + stands.width.ceil() > width + 0.5;
    (needs.min(width), is_beneath)
}

/// How high a select is in a place as wide as this.
pub fn select_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (width, label): (f32, Label),
) -> f32 {
    let mut high = field_height(theme, 1, false);
    let Some(control) = ui.control(id) else {
        return high;
    };
    let mut room = width;
    if label == Label::Above {
        let name = name_above(ui, theme, &control.name, width);
        high += (name.height + theme.space.xs3).ceil();
    } else if let Some(name) = beside(ui, theme, &control.name, label) {
        room -= name.width.ceil() + theme.space.xs2;
    }
    if let Kind::Select { chosen, options } = &control.kind {
        let option = chosen.and_then(|chosen| options.get(chosen));
        if divide(ui, theme, option, room).1 {
            high += (theme.space.xs3 + theme.small(theme.muted).line).ceil();
        }
    }
    high
}

/// Shows a select of the page: what is chosen, or `empty` where nothing is, in a frame as a field has. How that stands is
/// beside the frame, which is as wide as the name then, or beneath it where there is no room. A name that is too long for its
/// line gives up its middle. What is cut of all this is its hint, whole, while its list is closed.
pub fn select<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, label, empty): (Rect, Label, &str),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let Kind::Select { chosen, options } = &control.kind else {
        return;
    };
    let mut field = rect;
    if label == Label::Above {
        let name = name_above(ui, theme, &control.name, rect.width());
        ui.backend.text(rect.corner(), &name, Some(theme.ink));
        field.top += (name.height + theme.space.xs3).ceil();
    } else if let Some(name) = beside(ui, theme, &control.name, label) {
        let middle = rect.top + field_height(theme, 1, false) / 2.0;
        let at = Point::new(rect.left, (middle - name.height / 2.0).round());
        ui.backend.text(at, &name, None);
        field.left += name.width.ceil() + theme.space.xs2;
    }
    let option = chosen.and_then(|chosen| options.get(chosen));
    let (wide, is_beneath) = divide(ui, theme, option, field.width());
    let mut untold = Vec::new();
    if let Some(state) = option.and_then(|it| it.state.as_ref()) {
        let high = field_height(theme, 1, false);
        let from = if is_beneath {
            0.0
        } else {
            wide + theme.space.xs2
        };
        let (style, room) = (theme.small(theme.muted), field.width() - from);
        if ui.words(state, style.clone()).width > room {
            untold.push(state.clone());
        }
        let words = cut(ui, state, style, room);
        let top = if is_beneath {
            field.top + high + theme.space.xs3
        } else {
            field.top + (high - words.height) / 2.0
        };
        let at = Point::new(field.left + from, top.round());
        ui.backend.text(at, &words, None);
        field = Rect::sized(field.corner(), wide, high);
    }
    ui.place(id, field);
    let is_off = control.refused.is_some();
    let is_lit = !is_off && (ui.pointer_on(id).is_some() || ui.is_open(id));
    let (ground, edge) = match (is_off, is_lit) {
        (true, _) => (theme.bg.base, theme.outline),
        (false, true) => (theme.bg.hover, theme.primary.stroke),
        (false, false) => (theme.bg.control, theme.outline),
    };
    let ink = if is_off { theme.faint } else { theme.ink };
    ui.backend.fill(field, theme.radius.s, ground);
    ui.backend
        .edge(field, theme.radius.s, theme.width.thin, edge);
    let size = theme.size.m;
    let pad = theme.space.xs2 + theme.width.thin;
    let mark = Point::new(
        field.right - pad - size,
        (field.center().y - size / 2.0).round(),
    );
    glyph(ui.backend, octicons::CHEVRON_DOWN, mark, size, ink);
    let room = (field.width() - around(theme)).max(1.0);
    let style = theme.control(ink);
    let named = option.map_or(empty.to_owned(), |it| it.shown().to_string());
    let words = match option {
        Some(option) => cut_within(ui, &option.shown(), style.clone(), room),
        None => cut(ui, empty, theme.control(theme.muted), room),
    };
    if ui.words(&named, style).width > room {
        untold.insert(0, named);
    }
    if !untold.is_empty() && !ui.is_open(id) {
        hint_words(ui, theme, id, (field, &untold.join(", ")));
    }
    let at = Point::new(
        field.left + pad,
        (field.center().y - words.height / 2.0).round(),
    );
    ui.backend.text(at, &words, is_off.then_some(theme.faint));
    if ui.is_marked(id) {
        ring(ui, theme, field);
    }
    if let Some(opened) = ui.opened(id) {
        let popup = popup(ui, theme, field, &opened);
        ui.options(id, popup);
    }
}

/// What of a select's width isn't its words.
fn around(theme: &Theme) -> f32 {
    2.0 * (theme.space.xs2 + theme.width.thin) + theme.size.m + theme.space.xs3
}

fn beside<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    name: &str,
    label: Label,
) -> Option<Rc<Laid>> {
    (label == Label::Beside).then(|| ui.words(name, theme.small(theme.muted)))
}

/// How the open list looks.
fn popup<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    field: Rect,
    opened: &Opened<'_, I>,
) -> Popup<I> {
    let rows = Rows {
        theme: theme.clone(),
        offers: opened.offers.to_vec(),
        chosen: opened.chosen,
        active: opened.active,
        width: f32::INFINITY,
    };
    let widths = (0..rows.offers.len()).map(|index| rows.lay_out(ui.backend, index).width);
    let widest = widths.fold(0.0, f32::max).ceil() + 1.0 + rows.beside();
    popup_around(ui, theme, (field, false), widest, |width| {
        Box::new(Rows { width, ..rows })
    })
}

/// An open list by the control that it opened from, as wide as the widest of its options where there is room. It ends where the
/// control does, or begins there. `painter` paints options as wide as it is given.
pub(crate) fn popup_around<I: Clone + PartialEq + Hash>(
    ui: &Ui<'_, I>,
    theme: &Theme,
    (field, ends_there): (Rect, bool),
    widest: f32,
    painter: impl FnOnce(f32) -> Box<dyn Painter<I, Laid = Laid>>,
) -> Popup<I> {
    let gap = theme.space.xs3;
    let thin = theme.width.thin;
    // Of a list as wide as the words, a part is its edge and its scroll bar.
    let taken = widest - Popup::<I>::option_width(widest, thin);
    let window = ui.window().width() - 2.0 * gap;
    let most = theme.em(WIDEST).max(field.width()).min(window);
    let width = (widest + taken).clamp(field.width().min(most), most);
    let inside = Popup::<I>::option_width(width, thin);
    Popup {
        field,
        width,
        ends_there,
        gap,
        look: look(theme, inside),
        ground: theme.bg.base,
        edge: (thin, theme.outline),
        painter: painter(inside),
    }
}

/// The options in the open list.
struct Rows {
    theme: Theme,
    offers: Vec<Offer>,
    chosen: Option<usize>,
    active: Option<usize>,
    /// How wide each is.
    width: f32,
}

impl Rows {
    /// The room beside the words: the mark of the one that is chosen, and the space around.
    fn beside(&self) -> f32 {
        let theme = &self.theme;
        2.0 * theme.space.xs2 + theme.size.m + theme.space.xs3
    }

    /// An option's name, and under it how it stands and what more there is to say, broken to fit.
    fn lay_out(&self, backend: &mut dyn Backend, index: usize) -> Rc<Laid> {
        let (theme, option) = (&self.theme, &self.offers[index].option);
        let mut job = Job::new(&*option.name, theme.control(theme.ink));
        let more = [&option.state, &option.about].into_iter().flatten();
        let more: Vec<&str> = more.map(String::as_str).collect();
        if !more.is_empty() {
            let more = format!("\n{}", more.join(" \u{b7} "));
            job.push(&more, theme.small(theme.muted));
        }
        job.width = (self.width - self.beside()).max(1.0);
        backend.lay(job)
    }
}

impl<I> Painter<I> for Rows {
    type Laid = Laid;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Laid>, f32) {
        let laid = self.lay_out(backend, index);
        // As high as the select itself at least, for a finger.
        let high = laid.height + 2.0 * (self.theme.space.xs3 + self.theme.width.thin);
        (laid, high.ceil())
    }

    fn paint(&self, ui: &mut Ui<'_, I>, index: usize, rect: Rect, laid: &Laid) {
        let theme = &self.theme;
        let is_active = self.active == Some(index);
        let is_gone = self.offers[index].is_gone;
        let ink = match (is_active, is_gone) {
            (true, _) => Some(theme.primary.on),
            (false, true) => Some(theme.muted),
            (false, false) => None,
        };
        if is_active {
            ui.backend.fill(rect, 0.0, theme.primary.solid);
        }
        let left = rect.left + theme.space.xs2;
        let top = rect.top + theme.space.xs3 + theme.width.thin;
        let size = theme.size.m;
        if self.chosen == Some(index) {
            let line = theme.control(theme.ink).line;
            let at = Point::new(left, (top + (line - size) / 2.0).round());
            glyph(
                ui.backend,
                octicons::CHECK,
                at,
                size,
                ink.unwrap_or(theme.ink),
            );
        }
        let at = Point::new(left + size + theme.space.xs3, top);
        ui.backend.text(at, laid, ink);
        if is_gone {
            let ground = if is_active {
                theme.primary.solid
            } else {
                theme.bg.base
            };
            gone(ui, theme, (rect, at), laid, (ink, ground));
        }
    }
}

/// Says of an option that it is gone, over its row, whose words begin `at` there, on this ground: in the room at the end of a
/// line of them, from the last one up, so that nothing moves.
pub(crate) fn gone<I>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (rect, at): (Rect, Point),
    laid: &Laid,
    (ink, ground): (Option<Color>, Color),
) {
    let words = ui.backend.lay(Job::new(GONE, theme.small(theme.muted)));
    let right = rect.right - theme.space.xs2;
    let left = right - words.width.ceil();
    let most = left - theme.space.xs2 - at.x;
    let ends = |line: &Line| line.stops.last().map_or(0.0, |(_, x)| *x);
    let lines = laid.lines();
    let free = lines.iter().rfind(|line| ends(line) <= most);
    let Some(line) = free.or(lines.last()) else {
        return;
    };
    if free.is_none() {
        // None has any, so its name ends early, after a letter.
        let dots = Job::new("\u{2026}", theme.control(theme.ink));
        let dots = ui.backend.lay(dots);
        let mut stops = line.stops.iter().map(|(_, x)| *x);
        let end = stops.rfind(|x| x + dots.width <= most).unwrap_or(0.0);
        let (top, bottom) = (at.y + line.top, at.y + line.bottom);
        let behind = Rect::new(at.x + end, top, rect.right, bottom);
        ui.backend.fill(behind.cut(&rect), 0.0, ground);
        ui.backend.text(Point::new(at.x + end, top), &dots, ink);
    }
    let middle = at.y + f32::midpoint(line.top, line.bottom);
    let at = Point::new(left, (middle - words.height / 2.0).round());
    ui.backend.text(at, &words, ink);
}
