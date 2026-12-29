//! A button.

use crate::kbd::key_size;
use crate::{Theme, glyph, kbd, kbd_size};
use native_interface::Control;
use native_surface::{Backend, Color, Job, Laid, Point, Rect, Segment, Style};
use native_view::{Hint, Ui};
use std::hash::Hash;
use std::rc::Rc;

/// How much a button asks to be pressed: its fill, its edge and its ink, whatever it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one to press.
    Primary,
    /// Any other. One that [stays pressed](Control::is_pressed) has the look of what is chosen, as a row has.
    Plain,
    /// One that goes somewhere, as a link in a text does.
    Link,
    /// One that destroys something: the design's `danger` role. It shows an icon too, so that it isn't told apart by color
    /// alone (WCAG 1.4.1).
    Danger,
    /// The same among other actions on a thing, before anything is asked: plain, in the ink of `danger`. The one that goes ahead,
    /// in the dialog that asks, is [`Danger`](Self::Danger).
    Grave,
    /// One that says that something is amiss and leads to it, in the colors of the notice that it leads to.
    Notice,
}

/// What a button shows, in this order, whatever its [`Kind`] is. Words alone are content too: `"Open".into()`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Content<'a> {
    /// The icon.
    pub icon: Option<&'a [Segment]>,
    /// The words, which break onto lines where they have no room.
    pub words: Option<&'a str>,
    /// The key that does the same.
    pub key: Option<&'a str>,
}

impl<'a> From<&'a str> for Content<'a> {
    fn from(words: &'a str) -> Self {
        Self {
            words: Some(words),
            ..Self::default()
        }
    }
}

/// What a button shows, laid out in a row.
struct Row<'a> {
    icon: Option<&'a [Segment]>,
    words: Option<Rc<Laid>>,
    key: Option<&'a str>,
    /// How wide the row is, without what is around it.
    width: f32,
}

impl<'a> Row<'a> {
    /// Lays content out, its words broken onto lines to keep the row at most `most` wide.
    fn new<I: Clone + PartialEq + Hash>(
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        content: Content<'a>,
        most: f32,
    ) -> Self {
        let Content { icon, words, key } = content;
        let icon_wide = icon.map(|_| theme.size.m);
        let key_wide = key.map(|key| kbd_size(ui, theme, key).0);
        let beside = [icon_wide, key_wide].into_iter().flatten();
        let gap = theme.space.xs3;
        let words = words.map(|words| {
            let mut job = Job::new(words, theme.words(theme.ink));
            let taken: f32 = beside.clone().map(|wide| wide + gap).sum();
            // A little over, so that a name laid out at its own width isn't broken by rounding.
            job.width = (most - taken + 0.5).max(1.0);
            ui.backend.lay(job)
        });
        let all = beside.chain(words.as_ref().map(|it| it.width));
        let (sum, count) = all.fold((0.0, 0), |(sum, count), wide| (sum + wide, count + 1));
        Self {
            icon,
            words,
            key,
            width: sum + gap * (count as f32 - 1.0).max(0.0),
        }
    }

    /// Paints it from `left` on, in the middle of a place from top to bottom.
    fn paint<I: Clone + PartialEq + Hash>(
        &self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        (mut left, middle): (f32, f32),
        ink: Color,
    ) {
        let gap = theme.space.xs3;
        if let Some(icon) = self.icon {
            let size = theme.size.m;
            let at = Point::new(left.round(), (middle - size / 2.0).round());
            glyph(ui.backend, icon, at, size, ink);
            left += size + gap;
        }
        if let Some(words) = &self.words {
            let at = Point::new(left, middle - words.height / 2.0);
            ui.backend.text(at, words, Some(ink));
            left += words.width + gap;
        }
        if let Some(key) = self.key {
            let high = kbd_size(ui, theme, key).1;
            let at = Point::new(left.round(), (middle - high / 2.0).round());
            kbd(ui, theme, key, at, ink);
        }
    }
}

/// Shows a control as a button of a kind in a place, with its row from `left` on.
fn show<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (kind, id): (Kind, &I),
    (rect, left): (Rect, f32),
    row: &Row<'_>,
) {
    ui.place(id, rect);
    // One that isn't on the page can't be used.
    let is_usable = ui.takes_press(id);
    let (fill, edge, ink) = match kind {
        Kind::Primary if is_usable => (theme.primary.solid, theme.primary.solid, theme.primary.on),
        Kind::Link if is_usable => (theme.bg.base, theme.bg.base, theme.primary.ink),
        Kind::Danger if is_usable => (theme.danger.solid, theme.danger.solid, theme.danger.on),
        Kind::Grave if is_usable => {
            let (fill, edge, _) = plain(theme, true, ui.pointer_on(id).is_some());
            (fill, edge, theme.danger.ink)
        }
        Kind::Notice if is_usable => {
            let is_under = ui.pointer_on(id).is_some();
            let fill = if is_under {
                theme.bg.hover
            } else {
                theme.warning.tint
            };
            (fill, theme.warning.stroke, theme.ink)
        }
        Kind::Plain if is_usable && ui.control(id).and_then(|it| it.is_pressed) == Some(true) => {
            (theme.accent.tint, theme.accent.stroke, theme.ink)
        }
        _ => plain(theme, is_usable, ui.pointer_on(id).is_some()),
    };
    let (round, thin) = (theme.radius.s, theme.width.thin);
    ui.backend.fill(rect, round, fill);
    ui.backend.edge(rect, round, thin, edge);
    row.paint(ui, theme, (left, rect.center().y), ink);
    if ui.is_marked(id) {
        ring(ui, theme, rect);
    }
}

/// How wide and high a control is as a button.
pub fn button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
) -> (f32, f32) {
    button_size_within(ui, theme, id, f32::INFINITY)
}

/// How wide and high a control is as a button at most `most` wide, its name broken onto lines to fit.
pub fn button_size_within<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    most: f32,
) -> (f32, f32) {
    let name = ui.control(id).map_or("", |control| &control.name);
    label_size_within(ui, theme, name, most)
}

/// What a button with words shows at most `most` wide, laid out, and how wide and high it is with what is around it.
fn sized<'a, I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    content: Content<'a>,
    most: f32,
) -> (Row<'a>, (f32, f32)) {
    let (across, down) = (theme.space.xs, theme.space.xs3);
    let row = Row::new(ui, theme, content, most - 2.0 * across);
    let words = row.words.as_ref().map_or(0.0, |it| it.height);
    let icon = row.icon.map_or(0.0, |_| theme.size.m);
    let key = row.key.map_or(0.0, |key| kbd_size(ui, theme, key).1);
    let high = words.max(icon).max(key);
    let size = (
        (row.width + 2.0 * across).ceil(),
        (high + 2.0 * down).ceil(),
    );
    (row, size)
}

/// How wide and high a button that shows this is, shown or not, as for the room kept for one that may come.
pub fn label_size<'a, I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    content: impl Into<Content<'a>>,
) -> (f32, f32) {
    label_size_within(ui, theme, content, f32::INFINITY)
}

/// The same of one that is at most `most` wide, its words broken onto lines for that.
pub fn label_size_within<'a, I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    content: impl Into<Content<'a>>,
    most: f32,
) -> (f32, f32) {
    sized(ui, theme, content.into(), most).1
}

/// Shows a control of the page as a button. `place` says where its top left corner goes, given how wide and
/// high it is.
pub fn button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    id: &I,
    place: impl FnOnce(f32, f32) -> Point,
) -> Rect {
    button_within(ui, theme, kind, id, f32::INFINITY, place)
}

/// Shows a control of the page as a button at most `most` wide, its name broken onto lines to fit.
pub fn button_within<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    id: &I,
    most: f32,
    place: impl FnOnce(f32, f32) -> Point,
) -> Rect {
    // One that isn't on the page has no name.
    let name = ui.control(id).map_or("", |control| &control.name);
    button_saying(ui, theme, kind, (id, name), most, place)
}

/// Shows a control of the page as a button with [content](Content) of its own: an icon before its name, or fewer words than its
/// name has, where what stands beside it says the rest: `Pause` on the row of the file that it pauses. A tool is told the
/// name, which has to hold these words as they are, so that who speaks to the machine can say what they see (WCAG 2.5.3).
pub fn button_saying<'a, I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    (id, content): (&I, impl Into<Content<'a>>),
    most: f32,
    place: impl FnOnce(f32, f32) -> Point,
) -> Rect {
    let (row, (width, height)) = sized(ui, theme, content.into(), most);
    let rect = Rect::sized(place(width, height), width, height);
    // An icon stands on a whole pixel, and the words as far from it wherever the button is.
    let left = if row.icon.is_some() {
        (rect.left + theme.space.xs).round()
    } else {
        rect.center().x - row.width / 2.0
    };
    show(ui, theme, (kind, id), (rect, left), &row);
    rect
}

/// The same in a place that it fills, with what it says in the middle: one whose words change, and which neither moves nor grows
/// with them. Who measures the place takes the largest of what it may say.
pub fn button_filling<'a, I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    (id, content): (&I, impl Into<Content<'a>>),
    rect: Rect,
) {
    let row = sized(ui, theme, content.into(), rect.width()).0;
    let left = rect.center().x - row.width / 2.0;
    show(ui, theme, (kind, id), (rect, left), &row);
}

/// The words of a button that stands among other words, in the smallest size.
fn small_row<'a, I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    words: &str,
) -> Row<'a> {
    let words = ui.words(words, smallest(theme));
    Row {
        icon: None,
        width: words.width,
        words: Some(words),
        key: None,
    }
}

/// How wide a button of [`small_button`] is at the least to say this.
pub fn small_button_width(backend: &mut dyn Backend, theme: &Theme, words: &str) -> f32 {
    let words = backend.lay(Job::new(words, smallest(theme)));
    (words.width + 2.0 * theme.space.xs3).ceil()
}

fn smallest(theme: &Theme) -> Style {
    Style {
        size: theme.size.xs,
        ..theme.small(theme.ink)
    }
}

/// Shows a control of the page as a button with its name in the smallest size, in the middle of a place that it fills: one
/// that takes the place of other words, as a title's, and is to need no more room than those.
pub fn small_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    kind: Kind,
    id: &I,
    rect: Rect,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let row = small_row(ui, theme, &control.name);
    let left = rect.center().x - row.width / 2.0;
    show(ui, theme, (kind, id), (rect, left), &row);
}

/// The ground, the edge and the ink of a plain button, by whether it can be used and the pointer is on it. One that
/// can't be keeps its edge, and has the ground of the page and faint ink, as the web client's does.
fn plain(theme: &Theme, is_usable: bool, is_under: bool) -> (Color, Color, Color) {
    match (is_usable, is_under) {
        (false, _) => (theme.bg.base, theme.outline, theme.faint),
        (true, true) => (theme.bg.hover, theme.primary.stroke, theme.ink),
        (true, false) => (theme.bg.control, theme.outline, theme.ink),
    }
}

/// How wide and high a button of a glyph is, with its key where it has one.
pub fn glyph_button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    key: Option<&str>,
) -> (f32, f32) {
    glyph_size(ui.backend, theme, key)
}

/// The same before there is a frame to show it in, as where what there is room for decides what the frame has.
pub fn glyph_size(backend: &mut dyn Backend, theme: &Theme, key: Option<&str>) -> (f32, f32) {
    let around = 2.0 * (theme.space.xs2 + theme.width.thin);
    let high = action_size(backend, theme, None).1;
    let key = key.map_or(0.0, |key| theme.space.xs3 + key_size(backend, theme, key).0);
    // Any glyph is as wide.
    ((theme.size.m + key + around).ceil(), high)
}

/// Shows a control of the page as a glyph and the key that does the same, where one does, in a place of
/// [`glyph_button_size`]. Its name is its hint, with why it can't be used, or what is said about it where no key is shown, which shows under it while a person rests on it, and an accessibility tool is told it.
pub fn glyph_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (icon, key): (&[Segment], Option<&str>),
    rect: Rect,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let content = Content {
        icon: Some(icon),
        key,
        ..Content::default()
    };
    let row = Row::new(ui, theme, content, f32::INFINITY);
    let left = rect.left + theme.width.thin + theme.space.xs2;
    show(ui, theme, (Kind::Plain, id), (rect, left), &row);
    if ui.pointer_on(id).is_some() || ui.is_marked(id) {
        // What has no room beside the glyph, such as the name of a chord, stands with the name.
        let about = control.about.as_ref().filter(|_| key.is_none());
        let said = named(control, about);
        hint(ui, theme, id, (&said, rect));
    }
}

/// Gives a control its name as its hint, with why it can't be used or what is said about it, where something else stands for
/// it, such as a glyph or an app's name.
pub fn name_hint<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    rect: Rect,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let said = named(control, control.about.as_ref());
    hint(ui, theme, id, (&said, rect));
}

/// A control's name, with why it can't be used, or else what is said about it.
fn named<C>(control: &Control<C>, about: Option<&String>) -> String {
    match (&control.refused, about) {
        // It is gray, and nothing else that shows says why.
        (Some(why), _) => format!("{}: {why}", control.name),
        (None, Some(about)) => format!("{} ({about})", control.name),
        (None, None) => control.name.to_string(),
    }
}

/// How wide and high an action's button is, with its word or without. All of them are as high.
pub(crate) fn action_size(
    backend: &mut dyn Backend,
    theme: &Theme,
    word: Option<&str>,
) -> (f32, f32) {
    let around = 2.0 * (theme.space.xs2 + theme.width.thin);
    let high = theme.control(theme.ink).line + 2.0 * (theme.space.xs3 + theme.width.thin);
    let word = word.map_or(0.0, |word| {
        let laid = backend.lay(Job::new(word, theme.words(theme.ink)));
        theme.space.xs3 + laid.width
    });
    ((theme.size.m + word + around).ceil(), high.ceil())
}

/// Shows a control of the page as an action's button in a place of [`action_size`]: its icon, and its word where it has one
/// there. What isn't seen of it is its hint: its name without the word, and why it can't be used, or else what
/// more there is to know of it.
pub(crate) fn action_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    (kind, id): (Kind, &I),
    (icon, word): (&[Segment], Option<&str>),
    rect: Rect,
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let content = Content {
        icon: Some(icon),
        words: word,
        key: None,
    };
    let row = Row::new(ui, theme, content, f32::INFINITY);
    // In the middle, where there is room for something longer that it may come to say.
    let free = rect.width() - action_size(ui.backend, theme, word).0;
    let left = rect.left + theme.width.thin + theme.space.xs2 + (free / 2.0).max(0.0).floor();
    show(ui, theme, (kind, id), (rect, left), &row);
    if ui.pointer_on(id).is_none() && !ui.is_marked(id) {
        return;
    }
    let name = word.is_none().then(|| control.name.to_string());
    let more = control.refused.as_ref().or(control.about.as_ref());
    let said: Vec<String> = name.into_iter().chain(more.cloned()).collect();
    if said.is_empty() {
        return;
    }
    let said = said.join(": ");
    hint(ui, theme, id, (&said, rect));
}

/// How wide the words of a hint are at the most, in em: some forty letters of the interface's font.
const HINT: f32 = 24.0;

/// How wide the words of a hint in this style are at the most, where there is room for `most`.
pub(crate) fn hint_width(style: &Style, most: f32) -> f32 {
    (style.size * HINT).min(most)
}

/// Shows a control's name as its hint, by its place, where it shows a mark in place of that.
fn hint<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (name, rect): (&str, Rect),
) {
    let size = theme.size.s;
    let style = Style {
        size,
        line: (size * theme.leading.ui).round(),
        ..theme.words(theme.bg.base)
    };
    // What is said about a control may be long: it breaks where a line is easy to read, or a small window ends.
    let most = (ui.window().width() - 2.0 * theme.space.xs2).max(1.0);
    let width = hint_width(&style, most);
    let mut job = Job::new(name, style);
    job.width = width;
    let hint = Hint {
        words: ui.backend.lay(job),
        ground: theme.ink,
        pad: (theme.space.xs2, theme.space.xs3),
        gap: theme.space.xs3,
        waits: true,
    };
    ui.hint(id, rect, hint);
}

/// How wide and high a wide button is that has a glyph alone, such as an arrow.
pub fn mark_button_size<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
) -> (f32, f32) {
    let (_, high) = glyph_button_size(ui, theme, None);
    let thin = theme.width.thin;
    ((theme.size.m + 2.0 * (theme.space.s + thin)).ceil(), high)
}

/// Shows a control of the page as a wide button with a glyph alone, in a place of [`mark_button_size`]. Its name is its
/// hint, as a [`glyph_button`]'s is.
pub fn mark_button<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    id: &I,
    (icon, rect): (&[Segment], Rect),
) {
    let Some(control) = ui.control(id) else {
        return;
    };
    let content = Content {
        icon: Some(icon),
        ..Content::default()
    };
    let row = Row::new(ui, theme, content, f32::INFINITY);
    let left = rect.center().x - row.width / 2.0;
    show(ui, theme, (Kind::Plain, id), (rect, left), &row);
    if ui.pointer_on(id).is_some() || ui.is_marked(id) {
        hint(ui, theme, id, (&control.name, rect));
    }
}

/// The outline around what has the keyboard, just outside it.
pub fn ring<I>(ui: &mut Ui<'_, I>, theme: &Theme, rect: Rect) {
    let reach = theme.focus_reach - theme.width.thick / 2.0;
    let around = rect.inset(-reach, -reach);
    let corner = theme.radius.s + reach;
    ui.backend
        .edge(around, corner, theme.width.thick, theme.primary.ink);
}
