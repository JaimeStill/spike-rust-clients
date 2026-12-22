//! One frame of egui, as the toolkit uses it.

use crate::bridge::{self, theirs};
use crate::fonts;
use crate::lines;
use crate::path::Raster;
use crate::shaped::{self, Text, color};
use eframe::egui::containers::scroll_area::{ScrollBarVisibility, ScrollSource};
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    Align2, Context, CursorIcon, Event, Frame as Around, Id, Key, KeyboardShortcut, Margin,
    Modifiers, OpenUrl, Painter, Pos2, Rect as Box2, ScrollArea, Stroke, StrokeKind, TextBuffer,
    TextEdit, Theme, Ui, UiBuilder, ViewportCommand, pos2,
};
use native_toolkit::adapter::{Update, accesskit_id};
use native_toolkit::controls::aria::NodeId;
use native_toolkit::{
    Backend, Color, Doing, Field, Job, Laid, Paint, Path, Point, Rect, Shape, WebAddress,
};
use std::rc::Rc;
use std::time::Duration;
use unicode_segmentation::GraphemeCursor;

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

impl Backend for Frame<'_> {
    fn lay(&mut self, job: Job) -> Rc<Laid> {
        Rc::new(shaped::lay(self.ui.ctx(), job))
    }

    fn fonts(&self) -> u64 {
        bridge::with(self.ui.ctx(), |bridge| bridge.fonts)
    }

    fn clip(&mut self, rect: Rect) {
        self.painter = self.ui.painter().with_clip_rect(area(rect));
    }

    fn fill(&mut self, rect: Rect, round: f32, ink: Color) {
        let rect = area(rect);
        let [red, green, blue, alpha] = ink.parts();
        if alpha == 255 && rect.contains_rect(self.ui.ctx().content_rect()) {
            // egui blends every letter in the window by whether it is light on dark.
            let light = u16::from(red) + u16::from(green) + u16::from(blue);
            let is_dark = light < 3 * 128;
            let theme = if is_dark { Theme::Dark } else { Theme::Light };
            self.ui.ctx().set_theme(theme);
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

    fn edit(&mut self, node: NodeId, field: Field<'_>, doing: Doing<'_>) -> bool {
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
            bridge.shows(
                (accesskit_id(node), id, field.name.to_owned()),
                typed.is_some(),
            );
        });
        if doing.is_new {
            // egui keeps what it knew of a field by its name, which another may have had.
            let end = CCursorRange::one(CCursor::new(field.text.chars().count()));
            let mut state = TextEditState::default();
            state.cursor.set_char_range(Some(end));
            state.store(self.ui.ctx(), id);
        }
        let is_typed = typed.is_some();
        let mut before = None;
        if let Some(typed) = typed {
            let typed: Vec<_> = typed.iter().filter_map(theirs).collect();
            if typed.iter().any(|it| matches!(it, Event::Key { .. })) {
                before = selected(self.ui.ctx(), id).map(|it| it.primary.index.0);
            }
            self.ui.input_mut(|input| input.events.extend(typed));
        }
        let inside = UiBuilder::new()
            .id_salt(id)
            .max_rect(area(field.rect.inset(3.0, 3.0)));
        let mut show = |ui: &mut Ui| {
            let ink = color(field.style.color);
            let visuals = ui.visuals_mut();
            visuals.selection.bg_fill = color(field.marks.0);
            visuals.selection.stroke = Stroke::new(1.0, ink);
            visuals.text_cursor.stroke = Stroke::new(2.0, color(field.marks.1));
            let font = shaped::font(&field.style, &fonts::families(ui.ctx()));
            let mut lines = |ui: &Ui, text: &dyn TextBuffer, room: f32| {
                let (text, font) = (text.as_str().to_owned(), font.clone());
                let whole = LayoutJob::simple(text, font, ink, f32::INFINITY);
                let whole = lines::whole(ui.ctx(), whole);
                lines::held(&lines::broken(ui.ctx(), &whole, room).0, room)
            };
            let mut edit = if field.lines {
                TextEdit::multiline(field.text)
                    .layouter(&mut lines)
                    .desired_rows(1)
                    .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            } else {
                // Its line is lower than the toolkit's, so it stands in the middle of the place.
                TextEdit::singleline(field.text)
                    .min_size(ui.available_size())
                    .align(Align2::LEFT_CENTER)
            };
            edit = edit
                .id(id)
                .font(font.clone())
                .text_color(ink)
                .frame(Around::NONE.inner_margin(Margin::symmetric(5, 3)))
                .interactive(!doing.is_under)
                .desired_width(f32::INFINITY);
            let is_changed = ui.add(edit).changed();
            if is_typed {
                keep_letters_whole(ui.ctx(), id, field.text, before);
            }
            is_changed
        };
        let shown = self.ui.scope_builder(inside, |ui| {
            if field.lines {
                let mut scrolled = ScrollArea::vertical().min_scrolled_height(0.0);
                if doing.is_under {
                    // Its bar would show as the pointer passes over what lies on it.
                    scrolled = scrolled
                        .scroll_source(ScrollSource::NONE)
                        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden);
                }
                scrolled.show(ui, show).inner
            } else {
                show(ui)
            }
        });
        shown.inner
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
