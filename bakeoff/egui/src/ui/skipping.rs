//! A prototype, off unless `SAMPLE_SKIP` is set: leaves out the blocks that are off screen.
//!
//! It keeps each block's height and leaves that much space. Every frame it still draws the blocks at
//! the selection's ends and the ones beside them, because egui drops a selection whose ends it
//! doesn't see. It draws every block in the frame of a copy.
//!
//! It breaks three things. Blocks left out are missing from the accessibility tree, and Tab can't reach
//! their links. A change of width lays out everything in one frame. And a change of font or scale that
//! leaves the width alone goes unnoticed, so the blocks off screen keep their old heights.

use eframe::egui::{Event, Id, Rect, Sense, Ui, vec2};

use crate::model::markdown::Block;

/// What the last frame learned about the blocks.
#[derive(Debug, Default)]
pub struct Skipping {
    width: f32,
    heights: Vec<f32>,
    ends: Option<(usize, usize)>,
}

impl Skipping {
    /// Records that the block being drawn holds highlighted text.
    pub fn mark(ui: &Ui) {
        ui.data_mut(|data| data.insert_temp(highlighted(), true));
    }

    /// Draws the blocks that are needed, and leaves space for the rest. The last is always drawn, since
    /// it may still be growing.
    pub fn show<'a>(
        &mut self,
        ui: &mut Ui,
        blocks: impl Iterator<Item = &'a Block>,
        draw: impl Fn(&mut Ui, &Block),
    ) {
        let width = ui.available_width();
        let settled = if self.width == width && !copies(ui) {
            self.heights.len().saturating_sub(1)
        } else {
            0
        };
        let kept = self.ends.map(|(first, last)| [first, last]);
        let near = |index: usize| {
            let ends = kept.iter().flatten();
            ends.copied().any(|end| index.abs_diff(end) <= 1)
        };
        let mut heights = Vec::with_capacity(self.heights.len());
        let mut ends: Option<(usize, usize)> = None;
        for (index, block) in blocks.enumerate() {
            if index < settled && !near(index) {
                let size = vec2(width, self.heights[index]);
                if !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size)) {
                    ui.allocate_exact_size(size, Sense::hover());
                    heights.push(size.y);
                    continue;
                }
            }
            ui.data_mut(|data| data.insert_temp(highlighted(), false));
            let drawn = ui.push_id(index, |ui| draw(ui, block));
            heights.push(drawn.response.rect.height());
            if ui.data(|data| data.get_temp(highlighted())) == Some(true) {
                ends = Some((ends.map_or(index, |(first, _)| first), index));
            }
        }
        self.width = width;
        self.heights = heights;
        self.ends = ends;
    }
}

/// Whether this frame copies the selection.
pub fn copies(ui: &Ui) -> bool {
    ui.input(|input| {
        let mut events = input.events.iter();
        events.any(|event| matches!(event, Event::Copy | Event::Cut))
    })
}

fn highlighted() -> Id {
    Id::unique("a block holds highlighted text")
}
