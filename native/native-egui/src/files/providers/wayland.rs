//! Files dropped on the window on Wayland, which winit 0.30 doesn't tell. They are heard on the one data device that the
//! program has, the clipboard's: a compositor may tell no other. See `patched/smithay-clipboard/PATCHED.md`.

use super::uri_list;
use crate::files::{self, By};
use crate::window::Handles;
use eframe::egui::Context;
use native_toolkit::{FileList, Files, NoFiles, Point};
use raw_window_handle::RawWindowHandle;
use smithay_clipboard::{Drag, Limits, UriDrops};
use std::io::{Error, ErrorKind};

/// Hears for as long as it is kept.
pub type Drops = UriDrops;

/// Hears of what is dropped on the window of `handles`, where it is on Wayland.
pub fn hear(ctx: &Context, handles: Handles) -> Option<Drops> {
    let (_, RawWindowHandle::Wayland(window)) = handles else {
        return None;
    };
    let limits = Limits {
        bytes: FileList::MOST_BYTES,
        time: FileList::LONGEST,
    };
    let ctx = ctx.clone();
    let tell = move |drag| {
        // The compositor counts in the window's logical units, which a zoom of egui's makes larger.
        let zoom = ctx.zoom_factor();
        let place = |x: f64, y: f64| Some(Point::new(x as f32 / zoom, y as f32 / zoom));
        match drag {
            Drag::Over(x, y) => files::tell(&ctx, |door| door.take(Files::Over(place(x, y)))),
            Drag::Left => files::tell(&ctx, |door| door.take(Files::Left)),
            Drag::Dropped(x, y, list) => {
                let list = list.map_err(|why| unread(&why));
                let list = list.and_then(|list| uri_list::read(&list));
                files::arrive(&ctx, list, By::Drop(place(x, y)));
            }
        }
    };
    Some(UriDrops::attach(window.surface, limits, tell))
}

/// Why a list didn't come whole.
fn unread(why: &Error) -> NoFiles {
    match why.kind() {
        ErrorKind::FileTooLarge => NoFiles::TooLong,
        ErrorKind::TimedOut => NoFiles::TooSlow,
        ErrorKind::Interrupted => NoFiles::Failed("another drop came before it".to_owned()),
        _ => NoFiles::Failed(why.to_string()),
    }
}
