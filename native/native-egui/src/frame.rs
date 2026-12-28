//! One frame of egui, as the toolkit uses it.

use crate::bridge::{self, theirs};
use crate::letters::by_letters;
use crate::path::Raster;
use crate::shaped::{self, Text, color};
use crate::{fonts, lines};
use eframe::egui::containers::scroll_area::{ScrollBarVisibility, ScrollSource};
use eframe::egui::style::ScrollAnimation;
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    Align2, Context, CursorIcon, Event, Frame as Around, Id, ImeEvent, Key, KeyboardShortcut,
    Margin, Modifiers, OpenUrl, Painter, Pos2, Rect as Box2, ScrollArea, Sense, Stroke, StrokeKind,
    TextBuffer, TextEdit, Theme, Ui, UiBuilder, ViewportCommand, pos2,
};
use native_interface::aria::NodeId;
use native_surface::adapter::{Update, accesskit_id};
use native_surface::{
    Backend, Color, Dialog, Doing, Edited, Field, Job, Laid, Paint, Path, Picture, Point, Rect,
    Shape, TextAlign, WebAddress, caret_after, text_place,
};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use unicode_segmentation::GraphemeCursor;

/// How far within a field's edge egui's own begins.
const EDGE: f32 = 3.0;

pub struct Frame<'a> {
    ui: &'a mut Ui,
    painter: Painter,
    /// Made by the frame's first path.
    raster: Option<Raster>,
}

impl<'a> Frame<'a> {
    pub fn new(ui: &'a mut Ui) -> Self {
        let painter = ui.painter().clone();
        Self {
            ui,
            painter,
            raster: None,
        }
    }
}

fn place(at: Point) -> Pos2 {
    pos2(at.x, at.y)
}

fn area(rect: Rect) -> Box2 {
    Box2::from_min_max(pos2(rect.left, rect.top), pos2(rect.right, rect.bottom))
}

/// Has egui select all of a field's text.
fn select_all(ctx: &Context, id: Id, text: &str) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let all = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
    state.cursor.set_char_range(Some(all));
    state.store(ctx, id);
}

/// Whether an event would change a field's text.
fn is_writing(event: &Event) -> bool {
    match event {
        Event::Text(_) | Event::Paste(_) | Event::Cut | Event::Ime(_) => true,
        Event::Key { key, modifiers, .. } => match key {
            Key::Backspace | Key::Delete => true,
            Key::Enter => modifiers.shift,
            _ => false,
        },
        _ => false,
    }
}

/// Whether an event that would change a field's text has anything to change it by. An input method also says that its
/// state is another, by an event with no text, and nobody typed that.
fn has_effect(event: &Event) -> bool {
    match event {
        Event::Text(text) | Event::Ime(ImeEvent::Preedit { text, .. } | ImeEvent::Commit(text)) => {
            !text.is_empty()
        }
        Event::Ime(ImeEvent::DeleteSurrounding {
            before_chars,
            after_chars,
        }) => *before_chars > 0 || *after_chars > 0,
        Event::Ime(_) => false,
        _ => true,
    }
}

/// What is selected in a field, where it has been shown.
fn selected(ctx: &Context, id: Id) -> Option<CCursorRange> {
    TextEditState::load(ctx, id)?.cursor.char_range()
}

/// Moves the ends of a field's selection out of any letter they are within: egui's keys and hits go by character, and
/// a letter can be several. An end goes on to the letter's end, or to its start where a key took it back, from what was
/// `before`.
fn keep_letters_whole(ctx: &Context, id: Id, text: &str, before: Option<usize>) {
    let Some(range) = selected(ctx, id) else {
        return;
    };
    let whole = |own: CCursor| {
        let index = own.index.0;
        let at = text.char_indices().nth(index).map(|(at, _)| at);
        // At the text's end it is within none.
        let Some(at) = at else { return own };
        let mut cursor = GraphemeCursor::new(at, text.len(), true);
        if cursor.is_boundary(text, 0) != Ok(false) {
            return own;
        }
        let goes_back = before.is_some_and(|before| index < before);
        let to = if goes_back {
            cursor.prev_boundary(text, 0)
        } else {
            cursor.next_boundary(text, 0)
        };
        let Ok(Some(to)) = to else { return own };
        CCursor {
            index: text[..to].chars().count().into(),
            ..own
        }
    };
    let own = CCursorRange {
        primary: whole(range.primary),
        secondary: whole(range.secondary),
        ..range
    };
    if own != range
        && let Some(mut state) = TextEditState::load(ctx, id)
    {
        state.cursor.set_char_range(Some(own));
        state.store(ctx, id);
        // This frame shows it where egui had it.
        ctx.request_repaint();
    }
}

/// Puts a field's selection where it goes once the program shows this text in place of the one there was, which is
/// noted by [`note`]. egui leaves it as far from the text's start as it was.
fn follow(ctx: &Context, id: Id, text: &str) {
    let was = ctx.data(|data| data.get_temp::<Arc<str>>(id));
    let was = was.unwrap_or_default();
    if *was == *text {
        return;
    }
    let moved = |own: CCursor| {
        let at = was.char_indices().nth(own.index.0);
        let at = caret_after(&was, text, at.map_or(was.len(), |(at, _)| at));
        let before = text.get(..at).unwrap_or(text);
        CCursor::new(before.chars().count())
    };
    if let Some(mut state) = TextEditState::load(ctx, id)
        && let Some(range) = state.cursor.char_range()
    {
        let (from, at) = (moved(range.secondary), moved(range.primary));
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(from, at)));
        state.store(ctx, id);
    }
}

/// Notes the text that a field shows, for [`follow`].
fn note(ctx: &Context, id: Id, text: &str) {
    ctx.data_mut(|data| {
        let noted = data.get_temp_mut_or_default::<Arc<str>>(id);
        if **noted != *text {
            *noted = text.into();
        }
    });
}

/// Has egui blend the letters of the next pass on for this color behind them: it does so for the whole window, by whether they are
/// light on dark.
pub fn blend_for(ctx: &Context, ground: Color) {
    let [red, green, blue, _] = ground.parts();
    let light = u16::from(red) + u16::from(green) + u16::from(blue);
    let is_dark = light < 3 * 128;
    ctx.set_theme(if is_dark { Theme::Dark } else { Theme::Light });
}

impl Backend for Frame<'_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        Rc::new(shaped::lay(self.ui.ctx(), job))
    }

    fn fonts(&self) -> u64 {
        bridge::with(self.ui.ctx(), |bridge| bridge.fonts)
    }

    fn scale(&self) -> f32 {
        self.ui.ctx().pixels_per_point()
    }

    fn clip(&mut self, rect: Rect) {
        self.painter = self.ui.painter().with_clip_rect(area(rect));
    }

    fn fill(&mut self, rect: Rect, round: f32, ink: Color) {
        let rect = area(rect);
        if ink.parts()[3] == 255 && rect.contains_rect(self.ui.ctx().content_rect()) {
            blend_for(self.ui.ctx(), ink);
        }
        self.painter.rect_filled(rect, round, color(ink));
    }

    fn edge(&mut self, rect: Rect, round: f32, width: f32, ink: Color) {
        let stroke = Stroke::new(width, color(ink));
        self.painter
            .rect_stroke(area(rect), round, stroke, StrokeKind::Inside);
    }

    fn path(&mut self, path: &Path, paint: Paint) {
        let raster = self.raster.get_or_insert_default();
        raster.paint(&self.painter, path, paint);
    }

    fn picture(&mut self, rect: Rect, picture: &Picture) {
        let ctx = self.ui.ctx();
        let place = area(rect);
        if !self.painter.clip_rect().intersects(place) {
            return;
        }
        let shape = bridge::with(ctx, |bridge| bridge.paints(ctx, picture, place));
        if let Some(shape) = shape {
            self.painter.add(shape);
        }
    }

    fn text(&mut self, at: Point, laid: &Laid, ink: Option<Color>) {
        let Some(Text { galley, .. }) = laid.shaped().downcast_ref() else {
            return;
        };
        let (at, galley) = (place(at), galley.clone());
        match ink {
            Some(ink) => self
                .painter
                .galley_with_override_text_color(at, galley, color(ink)),
            None => self
                .painter
                .galley(at, galley, eframe::egui::Color32::PLACEHOLDER),
        }
    }

    fn edit(&mut self, node: NodeId, field: Field<'_>, doing: Doing<'_>) -> Edited {
        let typed = doing.typed;
        let id = Id::unique(("field", node.0));
        self.ui.memory_mut(|memory| {
            if typed.is_some() && !memory.has_focus(id) {
                memory.request_focus(id);
            } else if typed.is_none() {
                memory.surrender_focus(id);
            }
        });
        bridge::with(self.ui.ctx(), |bridge| {
            let told = doing.node.clone();
            bridge.shows(
                (accesskit_id(node), id, told),
                typed.is_some(),
                doing.is_new,
            );
        });
        if doing.is_new {
            // egui keeps what it knew of a field by its name, which another may have had.
            let end = CCursorRange::one(CCursor::new(field.text.chars().count()));
            let mut state = TextEditState::default();
            state.cursor.set_char_range(Some(end));
            state.store(self.ui.ctx(), id);
        } else {
            follow(self.ui.ctx(), id, field.text);
        }
        if doing.is_whole {
            select_all(self.ui.ctx(), id, field.text);
        }
        let is_typed = typed.is_some();
        let has_keys = typed.is_some_and(|typed| {
            let is_key = |it: &native_surface::Event| {
                use native_surface::Event::{Key, Own, Text};
                matches!(it, Key(_) | Own(_) | Text(_))
            };
            typed.iter().any(is_key)
        });
        let caret = |ui: &Ui| selected(ui.ctx(), id).map(|it| it.primary.index.0);
        let stood = caret(self.ui);
        let mut before = None;
        let mut is_refused = false;
        if let Some(typed) = typed {
            let mut typed: Vec<_> = typed.iter().filter_map(theirs).collect();
            if doing.is_held {
                // egui itself would leave the text, and lose the selection.
                is_refused = typed.iter().any(|it| is_writing(it) && has_effect(it));
                for event in typed.iter_mut().filter(|it| **it == Event::Cut) {
                    *event = Event::Copy;
                }
                typed.retain(|it| !is_writing(it));
            }
            // One it knows nothing of yet has its caret at the text's end, or is given it there.
            if let Some(range) = selected(self.ui.ctx(), id) {
                let range = (range.secondary.index.0, range.primary.index.0);
                typed = by_letters(typed, field.text, range, field.lines);
            }
            if typed.iter().any(|it| matches!(it, Event::Key { .. })) {
                before = selected(self.ui.ctx(), id).map(|it| it.primary.index.0);
            }
            self.ui.input_mut(|input| input.events.extend(typed));
        }
        // egui has one switch for the pointer and the keys, and a person types on wherever the pointer rests. So a field with
        // the focus stays switched on, and what lies over it takes the pointer from it, as one of egui's own widgets there
        // would.
        let is_on = !doing.is_under || is_typed;
        let line = field.style.line;
        let place = text_place(field.rect, line, field.lines);
        // The bar of what scrolls stands nearer the edge than the text does.
        let mut own = field.rect.inset(EDGE, EDGE);
        let mut margin = Margin::same(EDGE as i8);
        margin.left = (place.left - own.left).round() as i8;
        margin.right = margin.left;
        if field.lines {
            // Above and below several lines nothing is part of what scrolls, so that each line is whole. A little more
            // than its lines, so that no rounding makes them too many for it.
            (own.top, own.bottom) = (place.top, place.bottom + 0.25);
            (margin.top, margin.bottom) = (0, 0);
        }
        let inside = UiBuilder::new().id_salt(id).max_rect(area(own));
        // What can't be changed is another kind of text to egui, which it shows and selects all the same.
        let held = doing.is_held.then(|| field.text.clone());
        let mut held = held.as_deref();
        let mut show = |ui: &mut Ui| {
            let ink = color(field.style.color);
            let visuals = ui.visuals_mut();
            visuals.selection.bg_fill = color(field.marks.0);
            visuals.selection.stroke = Stroke::new(1.0, ink);
            visuals.text_cursor.stroke = Stroke::new(2.0, color(field.marks.1));
            let font = shaped::font(&field.style, &fonts::families(ui.ctx()));
            let mut lines = |ui: &Ui, text: &dyn TextBuffer, room: f32| {
                let (text, font) = (text.as_str().to_owned(), font.clone());
                let mut whole = LayoutJob::simple(text, font, ink, f32::INFINITY);
                for section in &mut whole.sections {
                    section.format.line_height = Some(line);
                }
                let whole = lines::whole(ui.ctx(), whole);
                lines::held(
                    &lines::broken(ui.ctx(), &whole, room, TextAlign::Start).0,
                    room,
                )
            };
            let mut alone = |ui: &Ui, text: &dyn TextBuffer, _room: f32| {
                let (text, font) = (text.as_str().to_owned(), font.clone());
                lines::whole(ui.ctx(), LayoutJob::simple_singleline(text, font, ink))
            };
            let is_held = held.is_some();
            let text: &mut dyn TextBuffer = match &mut held {
                Some(text) => text,
                None => &mut *field.text,
            };
            let mut edit = if field.lines {
                TextEdit::multiline(text)
                    .layouter(&mut lines)
                    .desired_rows(1)
                    .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            } else {
                // Its line is lower than the toolkit's, so it stands in the middle of the place. Enter is the program's, and leaves
                // the focus alone: egui would give that up, and show no caret until another frame came.
                TextEdit::singleline(text)
                    .layouter(&mut alone)
                    .return_key(None)
                    .min_size(ui.available_size())
                    .align(if field.is_short {
                        Align2::CENTER_CENTER
                    } else {
                        Align2::LEFT_CENTER
                    })
            };
            edit = edit
                .id(id)
                .font(font.clone())
                .text_color(ink)
                .frame(Around::NONE.inner_margin(margin))
                .interactive(is_on)
                .desired_width(f32::INFINITY);
            let is_changed = ui.add(edit).changed() && !is_held;
            if is_typed {
                keep_letters_whole(ui.ctx(), id, field.text, before);
            }
            is_changed
        };
        let clip = self.painter.clip_rect();
        let shown = self.ui.scope_builder(inside, |ui| {
            ui.shrink_clip_rect(clip);
            if field.lines {
                let mut scrolled = ScrollArea::vertical().min_scrolled_height(0.0);
                if doing.is_under {
                    // Its bar would show as the pointer passes over what lies on it.
                    scrolled = scrolled
                        .scroll_source(ScrollSource::NONE)
                        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
                }
                // What scrolls comes to rest on a whole line, at once: told in one frame, and shown in the next.
                ui.style_mut().scroll_animation = ScrollAnimation::none();
                let rest = id.with("rest");
                if let Some(offset) = ui.data_mut(|data| data.remove_temp::<f32>(rest)) {
                    scrolled = scrolled.vertical_scroll_offset(offset);
                }
                let shown = scrolled.show(ui, show);
                let is_moving = shown.state.velocity().y.abs() > 0.0
                    || ui.input(|input| {
                        input.pointer.any_down() || input.smooth_scroll_delta().y.abs() > 0.0
                    });
                let offset = shown.state.clamped_offset().y;
                let whole = (offset / line).round() * line;
                if !is_moving && (whole - offset).abs() > 0.5 {
                    ui.data_mut(|data| data.insert_temp(rest, whole));
                    ui.ctx().request_repaint();
                }
                shown.inner
            } else {
                show(ui)
            }
        });
        if doing.is_under && is_typed {
            let taken = area(field.rect).intersect(clip);
            self.ui
                .interact(taken, id.with("over"), Sense::CLICK | Sense::DRAG);
        }
        if doing.is_whole && self.ui.input(|input| input.pointer.any_pressed()) {
            // It has set its caret by the press since, where that ended in the same frame.
            select_all(self.ui.ctx(), id, field.text);
        }
        note(self.ui.ctx(), id, field.text);
        Edited {
            is_changed: shown.inner || is_refused,
            has_caret_moved: has_keys && caret(self.ui) != stood,
        }
    }

    fn point(&mut self, shape: Shape) {
        self.ui.ctx().set_cursor_icon(match shape {
            Shape::Hand => CursorIcon::PointingHand,
            Shape::Text => CursorIcon::Text,
        });
    }

    fn visit(&mut self, page: &WebAddress) {
        self.ui.ctx().open_url(OpenUrl::new_tab(page.as_str()));
    }

    fn copy(&mut self, text: String) {
        self.ui.ctx().copy_text(text);
    }

    fn pick(&mut self, dialog: Option<Dialog>) {
        bridge::with(self.ui.ctx(), |bridge| bridge.door.pick(dialog));
        // It wakes the window's loop, which opens the dialog, and brings the frame that hears an answer given at once.
        self.ui.ctx().request_repaint();
    }

    fn is_picking(&self) -> bool {
        bridge::with(self.ui.ctx(), |bridge| bridge.door.picking.is_open())
    }

    fn is_placing(&self) -> bool {
        bridge::with(self.ui.ctx(), |bridge| bridge.door.picking.is_for_place())
    }

    fn wake_after(&mut self, time: Duration) {
        self.ui.ctx().request_repaint_after(time);
    }

    fn close(&mut self) {
        self.ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }

    fn update(&mut self, update: Update) {
        bridge::with(self.ui.ctx(), |bridge| bridge.keep_update(update));
    }
}
