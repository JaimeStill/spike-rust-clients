//! The streamed answer, drawn from parsed Markdown as labels one selection can cross.

use std::ops::Range;
use std::sync::Arc;

use eframe::egui::epaint::text::VariationCoords;
use eframe::egui::text::{CCursor, LayoutJob, TextFormat};
use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{
    CursorIcon, FontId, Frame, Galley, Grid, Label, Margin, Pos2, Rect, Role, ScrollArea, Sense,
    Shape, Stroke, StrokeKind, TextStyle, Ui, WidgetInfo,
};

use eframe::egui::{style::ScrollAnimation, vec2};

use crate::model::markdown::{Block, Style, Text};
use crate::model::stream::Stream;

use super::skipping::{Skipping, copies};

const INDENT: f32 = 22.0;
const EDGE_SPEED: f32 = 24.0;

/// Shows the answer, following its end while it arrives.
pub fn show(ui: &mut Ui, stream: &Stream, skipping: Option<&mut Skipping>) {
    if stream.blocks().next().is_none() && !stream.is_live() {
        ui.weak("No answer yet.");
        return;
    }
    let follows = ui.data_mut(|data| {
        let follows = data.get_temp_mut_or_default::<bool>(ui.unique_id());
        *follows |= stream.is_live();
        *follows
    });
    let view = ui.available_rect_before_wrap();
    ScrollArea::vertical()
        .auto_shrink(false)
        .stick_to_bottom(follows)
        .show(ui, |ui| {
            scroll_at_edge(ui, view);
            ui.spacing_mut().item_spacing.y = 10.0;
            if let Some(skipping) = skipping {
                skipping.show(ui, stream.blocks(), show_block);
                return;
            }
            for (index, block) in stream.blocks().enumerate() {
                ui.push_id(index, |ui| show_block(ui, block));
            }
        });
}

fn scroll_at_edge(ui: &Ui, view: Rect) {
    let (origin, pointer, down) = ui.input(|input| {
        let pointer = &input.pointer;
        (
            pointer.press_origin(),
            pointer.interact_pos(),
            pointer.primary_down(),
        )
    });
    let (Some(origin), Some(pointer), true) = (origin, pointer, down) else {
        return;
    };
    if !view.contains(origin) {
        return;
    }
    let past = if pointer.y > view.bottom() {
        pointer.y - view.bottom()
    } else if pointer.y < view.top() {
        pointer.y - view.top()
    } else {
        return;
    };
    let delta = vec2(0.0, -past.clamp(-EDGE_SPEED, EDGE_SPEED));
    ui.scroll_with_delta_animation(delta, ScrollAnimation::none());
    ui.ctx().request_repaint();
}

fn show_block(ui: &mut Ui, block: &Block) {
    match block {
        Block::Heading(level, text) => {
            let size = [20.0, 17.0, 15.0][usize::from(*level - 1).min(2)];
            let response = words(ui, text, size, true, None);
            ui.ctx().accesskit_node_builder(response, |node| {
                node.set_role(Role::Heading);
                node.clear_value();
                node.set_label(text.plain.clone());
                node.set_level(usize::from(*level));
            });
        }
        Block::Paragraph(text) => {
            words(ui, text, 14.0, false, None);
        }
        Block::Item(depth, marker, text) => {
            words(ui, text, 14.0, false, Some((*depth, marker)));
        }
        Block::Quote(text) => {
            let quote = Frame::new()
                .inner_margin(Margin {
                    left: 12,
                    ..Margin::ZERO
                })
                .show(ui, |ui| words(ui, text, 14.0, false, None));
            let line = Stroke::new(3.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
            let rect = quote.response.rect;
            ui.painter().vline(rect.left() + 1.5, rect.y_range(), line);
        }
        Block::Code(code) => {
            reserve_scroll_bar(ui);
            Frame::new()
                .fill(ui.visuals().code.bg_color)
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ScrollArea::horizontal()
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let font = TextStyle::Monospace.resolve(ui.style());
                            let job = LayoutJob::simple(
                                code.clone(),
                                font,
                                ui.visuals().text_color(),
                                f32::INFINITY,
                            );
                            selectable(ui, Label::new(job).extend());
                        });
                });
        }
        Block::Table(rows) => {
            reserve_scroll_bar(ui);
            ScrollArea::horizontal()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    Grid::new("table")
                        .striped(true)
                        .min_row_height(0.0)
                        .cell_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            for (index, row) in rows.iter().enumerate() {
                                for (column, cell) in row.iter().enumerate() {
                                    ui.push_id((index, column), |ui| {
                                        words(ui, cell, 14.0, index == 0, None);
                                    });
                                }
                                ui.end_row();
                            }
                        });
                });
        }
        Block::Rule => {
            ui.separator();
        }
    }
}

fn words(
    ui: &mut Ui,
    text: &Text,
    size: f32,
    strong: bool,
    item: Option<(usize, &String)>,
) -> eframe::egui::Id {
    let mut job = LayoutJob::default();
    let mut offset = 0;
    if let Some((depth, marker)) = item {
        let lead = format!("{marker} ");
        offset = lead.len();
        let look = format(ui, size, strong, Style::default(), false);
        let start = INDENT * depth as f32;
        let lead_width = ui
            .painter()
            .layout_no_wrap(lead.clone(), look.font_id.clone(), look.color)
            .size()
            .x;
        job.append(&lead, start, look);
        if let Some(section) = job.sections.first_mut() {
            section.wrap_indent = start + lead_width;
        }
    }
    for (range, style) in &text.runs {
        let linked = text
            .links
            .iter()
            .any(|(link, _)| link.contains(&range.start));
        job.append(
            &text.plain[range.clone()],
            0.0,
            format(ui, size, strong, *style, linked),
        );
    }
    let (id, pos, galley) = selectable(ui, Label::new(job));
    for (index, (range, target)) in text.links.iter().enumerate() {
        let range = range.start + offset..range.end + offset;
        link(ui, pos, &galley, range, target, index);
    }
    id
}

fn format(ui: &Ui, size: f32, strong: bool, style: Style, linked: bool) -> TextFormat {
    let visuals = ui.visuals();
    let color = if linked {
        visuals.hyperlink_color
    } else {
        visuals.text_color()
    };
    let line = |on| {
        if on {
            Stroke::new(1.0, color)
        } else {
            Stroke::NONE
        }
    };
    let mut format = TextFormat {
        font_id: FontId::proportional(size),
        line_height: Some((size * 1.5).round()),
        color,
        italics: style.emphasis,
        underline: line(linked),
        strikethrough: line(style.struck),
        ..TextFormat::default()
    };
    if strong || style.strong {
        format.coords = VariationCoords::new([("wght", 650.0)]);
    }
    if style.code {
        format.font_id = FontId::monospace(size - 1.0);
        format.background = visuals.code.bg_color;
        format.background_margin = Margin::symmetric(3, 0);
        format.background_corner_radius = 3.into();
    }
    format
}

fn reserve_scroll_bar(ui: &mut Ui) {
    let scroll = &mut ui.spacing_mut().scroll;
    scroll.floating_allocated_width = scroll.bar_width;
}

/// A label that takes part in the shared selection.
///
/// egui 0.38.1 copies the whole of a label in which a selection's end selects nothing, so on a copy
/// this hands over the labels that showed no highlight without their text.
/// See <https://github.com/emilk/egui/issues/9184>.
fn selectable(ui: &mut Ui, label: Label) -> (eframe::egui::Id, Pos2, Arc<Galley>) {
    let (pos, galley, response) = label.selectable(true).layout_in_ui(ui);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, galley.text()));
    let color = ui.visuals().text_color();
    let mut given = galley.clone();
    if copies(ui) && !ui.data(|data| data.get_temp(response.id)).unwrap_or(false) {
        let bare = Arc::make_mut(&mut given);
        Arc::make_mut(&mut bare.job).text.clear();
    }
    LabelSelectionState::label_text_selection(
        ui,
        &response,
        pos,
        given.clone(),
        color,
        Stroke::NONE,
    );
    let highlighted = ui.ctx().graphics(|graphics| {
        let shapes = graphics.get(ui.layer_id())?;
        match &shapes.all_entries().last()?.shape {
            Shape::Text(text) => Some(!Arc::ptr_eq(&text.galley, &given)),
            _ => None,
        }
    });
    let highlighted = highlighted.unwrap_or(false);
    ui.data_mut(|data| data.insert_temp(response.id, highlighted));
    if highlighted {
        Skipping::mark(ui);
    }
    (response.id, pos, galley)
}

fn link(ui: &Ui, pos: Pos2, galley: &Galley, range: Range<usize>, target: &str, index: usize) {
    let name = galley.text()[range.clone()].to_owned();
    let characters = |end: usize| galley.text()[..end].chars().count();
    let start = galley.pos_from_cursor(CCursor::new(characters(range.start)));
    let end = galley.pos_from_cursor(CCursor::new(characters(range.end)));
    let offset = pos.to_vec2();
    let rects: Vec<Rect> = galley
        .rows
        .iter()
        .map(|row| row.rect())
        .filter(|row| row.bottom() > start.top() + 1.0 && row.top() < end.bottom() - 1.0)
        .map(|row| {
            let first = row.y_range().contains(start.center().y);
            let last = row.y_range().contains(end.center().y);
            let left = if first { start.left() } else { row.left() };
            let right = if last { end.right() } else { row.right() };
            Rect::from_x_y_ranges(left..=right, row.y_range()).translate(offset)
        })
        .collect();

    let mut response: Option<eframe::egui::Response> = None;
    for (part, rect) in rects.iter().enumerate() {
        let sense = if part == 0 {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let id = ui.unique_id().with(("link", index, part));
        let piece = ui.interact(*rect, id, sense);
        response = Some(match response {
            Some(whole) => whole | piece,
            None => piece,
        });
    }
    let Some(response) = response else { return };
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, &name));
    if response.has_focus() {
        for rect in &rects {
            let stroke = ui.visuals().widgets.active.bg_stroke;
            ui.painter()
                .rect_stroke(rect.expand(2.0), 3.0, stroke, StrokeKind::Outside);
        }
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if response.clicked() {
        println!("{target}");
    }
}
