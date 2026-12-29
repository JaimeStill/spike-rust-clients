//! The components native clients are built from.
//!
//! Each is shown with a [`native_view::Ui`], and neither knows what lies beneath that.
//! [`native_markdown`] holds what a [`Transcript`] shows and what is selected in it.

mod actions;
mod body;
mod busy;
mod button;
mod choice;
mod contents;
mod entry;
mod field;
mod flow;
mod grips;
mod kbd;
mod leaves;
mod line;
mod link;
mod look;
mod marked;
mod pieces;
mod player;
mod preview;
mod progress;
mod row;
mod said;
mod select;
mod slider;
mod step;
mod stepper;
mod table;
mod tabs;
mod transcript;
mod tree;
mod waterfall;
mod wave;

pub use actions::{Action, Actions};
pub use body::{Body, Layout, Scrolled, SizeOf};
pub use busy::busy;
pub use button::{
    Content, Kind, button, button_filling, button_saying, button_size, button_size_within,
    button_within, glyph_button, glyph_button_size, glyph_size, label_size, label_size_within,
    mark_button, mark_button_size, name_hint, ring, small_button, small_button_width,
};
pub use choice::{check, check_size, choice, choice_height, choice_height_of, chosen_place};
pub use contents::Contents;
pub use entry::{Entries, EntryList};
pub use field::{Prompt, area_height, field, field_height, named_height};
pub use flow::flow;
pub use grips::{Grip, declare_grips, show_grips};
pub use kbd::{kbd, kbd_size};
pub use leaves::{Enlarge, Leaf, LeafRoom, Leaves, Sheaf};
pub use line::{hint_all, in_lines, line};
pub use link::{link, link_size};
pub use look::look;
pub use marked::Marked;
pub use native_design::glyph::glyph;
pub use native_design::{
    Durations, Families, Leading, Radii, Scale, Sizes, Spaces, Surfaces, Theme, Widths, glyph,
    layout,
};
pub use native_tokens as tokens;
pub use pieces::Each;
pub use player::{InPlayer, Player, PlayerAct, PlayerBar};
pub use preview::{preview, preview_height};
pub use progress::{progress, progress_height};
pub use row::{Asks, Row, RowLaid, Tone, row_back, row_line, row_ring, width_beside};
pub use said::said;
pub use select::{Label, select, select_height, select_size, select_width};
pub use slider::{shaped_slider, slider, slider_height};
pub use step::{StepMark, step, step_size};
pub use stepper::{stepper, stepper_height, stepper_inline, stepper_inline_size};
pub use table::{Cap, Cell, Table, TableLaid};
pub use tabs::{tab, tab_size, tabs, tabs_size};
pub use transcript::{
    Command, Destination, Inside, Lead, LinkKey, Names, Over, Scroll, Sheet, Transcript,
};
pub use tree::{Rows, Tree};
pub use waterfall::{Axis, Lane, Track, Waterfall};
pub use wave::{Loudness, Wave, wave};
