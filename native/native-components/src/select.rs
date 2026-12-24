//! A select: what is chosen on one line, and the list of its options over everything while it is open.
//!
//! What the keys and the pointer do, and which list is open, is the toolkit's ([`Popup`]).

use crate::field::{cut, name_above};
use crate::glyph::octicons;
use crate::{Theme, field_height, glyph, ring};
use native_toolkit::controls::{Kind, SelectOption};
use native_toolkit::{Backend, Job, Laid, Painter, Point, Popup, Rect, Style, Ui};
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

/// How wide a select is that shows every one of its options whole, with its name where that stands beside it, up to `most`.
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
    let widths = options.iter().map(|it| it.value());
    let widths = widths.map(|text| ui.words(&text, style.clone()).width);
    let widest = widths.fold(0.0, f32::max);
    let name = beside(ui, theme, &control.name, label)
        .map_or(0.0, |name| name.width.ceil() + theme.space.xs2);
    (name + widest.ceil() + 1.0 + around(theme)).min(most)
}

/// How high a select is in a place as wide as this.
pub fn select_height<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (width, label): (f32, Label),
) -> f32 {
    let high = field_height(theme, 1, false);
    let control = ui.control(id).filter(|_| label == Label::Above);
    control.map_or(high, |control| {
        let name = name_above(ui, theme, &control.name, width);
        (name.height + theme.space.xs3).ceil() + high
    })
}

/// Shows a select of the page: what is chosen, or `empty` where nothing is, in a frame as a field has. Where a name is too
/// long for its line it ends early, and how it stands still shows whole.
pub fn select<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (rect, label, empty): (Rect, Label, &str),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let Kind::Select { chosen, options } = control.kind else {
        return;
    };
    let mut field = rect;
    if label == Label::Above {
        let name = name_above(ui, theme, &control.name, rect.width());
        ui.backend.text(rect.corner(), &name, Some(theme.ink));
        field.top += (name.height + theme.space.xs3).ceil();
    } else if let Some(name) = beside(ui, theme, &control.name, label) {
        let at = Point::new(rect.left, (rect.center().y - name.height / 2.0).round());
        ui.backend.text(at, &name, None);
        field.left += name.width.ceil() + theme.space.xs2;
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
    glyph(ui, octicons::CHEVRON_DOWN, mark, size, ink);
    let room = (field.width() - around(theme)).max(1.0);
    let style = theme.control(ink);
    let words = match chosen.and_then(|chosen| options.get(chosen)) {
        Some(option) => value(ui, option, &style, room),
        None => cut(ui, empty, theme.control(theme.muted), room),
    };
    let at = Point::new(
        field.left + pad,
        (field.center().y - words.height / 2.0).round(),
    );
    ui.backend.text(at, &words, is_off.then_some(theme.faint));
    if ui.is_marked(id) {
        ring(ui, theme, field);
    }
    if ui.is_open(id) {
        let popup = popup(ui, theme, id, (field, options, chosen));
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

/// What is chosen, on one line this wide: its name ends early before how it stands does.
fn value<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    option: &SelectOption<()>,
    style: &Style,
    width: f32,
) -> Rc<Laid> {
    let whole = ui.words(&option.value(), style.clone());
    let Some(state) = option.state.as_ref().filter(|_| whole.width > width) else {
        return cut(ui, &option.value(), style.clone(), width);
    };
    let state = format!(" \u{b7} {state}");
    let left = width - ui.words(&state, style.clone()).width - 1.0;
    let name = cut(ui, &option.name, style.clone(), left.max(0.0));
    cut(
        ui,
        &format!("{}{state}", name.job.text),
        style.clone(),
        width,
    )
}

/// How the open list looks.
fn popup<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (field, options, chosen): (Rect, Vec<SelectOption<()>>, Option<usize>),
) -> Popup<I> {
    let rows = Rows {
        theme: theme.clone(),
        options,
        chosen,
        active: ui.active_option(id),
        width: f32::INFINITY,
    };
    let widths = (0..rows.options.len()).map(|index| rows.lay_out(ui.backend, index).width);
    let widest = widths.fold(0.0, f32::max).ceil() + 1.0 + rows.beside();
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
        gap,
        look: theme.look(inside),
        ground: theme.bg.base,
        edge: (thin, theme.outline),
        painter: Box::new(Rows {
            width: inside,
            ..rows
        }),
    }
}

/// The options in the open list.
struct Rows {
    theme: Theme,
    options: Vec<SelectOption<()>>,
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
        let (theme, option) = (&self.theme, &self.options[index]);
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
        let ink = is_active.then_some(theme.primary.on);
        if is_active {
            ui.backend.fill(rect, 0.0, theme.primary.solid);
        }
        let left = rect.left + theme.space.xs2;
        let top = rect.top + theme.space.xs3 + theme.width.thin;
        let size = theme.size.m;
        if self.chosen == Some(index) {
            let line = theme.control(theme.ink).line;
            let at = Point::new(left, (top + (line - size) / 2.0).round());
            glyph(ui, octicons::CHECK, at, size, ink.unwrap_or(theme.ink));
        }
        let at = Point::new(left + size + theme.space.xs3, top);
        ui.backend.text(at, laid, ink);
    }
}
