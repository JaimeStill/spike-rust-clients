//! What a person did, as a backend tells it: one frame's input, and the events in it.

use crate::{Files, Point};
use native_interface::Press;
use native_interface::aria::{Action, NodeId};
use std::any::Any;
use std::fmt;
use std::sync::Arc;

/// How long after a press another in the same place is the second of a double click, or of a double tap, in seconds: what the
/// system that this runs on takes where a person has set nothing else.
///
/// | System | Seconds | By |
/// |---|---|---|
/// | Windows | 0.5 | [`SetDoubleClickTime`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setdoubleclicktime) |
/// | macOS | 0.5 | Apple's pages name no number, only [where to ask](https://developer.apple.com/documentation/appkit/nsevent/doubleclickinterval); it is what is commonly taken, as by [Ghostty](https://github.com/ghostty-org/ghostty) where it can't ask |
/// | Android | 0.3 | [`DOUBLE_TAP_TIMEOUT`](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/view/ViewConfiguration.java) |
/// | Linux, and any other | 0.4 | [GTK](https://docs.gtk.org/gtk4/property.Settings.gtk-double-click-time.html), and [Qt](https://github.com/qt/qtbase/blob/dev/src/gui/kernel/qplatformtheme.cpp) |
///
/// It is the one place that says so: a backend whose framework counts clicks too gives it this.
pub const DOUBLE_CLICK: f64 = if cfg!(any(target_os = "windows", target_os = "macos")) {
    0.5
} else if cfg!(target_os = "android") {
    0.3
} else {
    0.4
};

/// What happened since the last frame, and how things stand.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// What happened, in order.
    pub events: Vec<Event>,
    /// How far the wheel turned, or two fingers moved.
    pub wheel: Wheel,
    /// The same to the side, as a wheel does with Shift. To the right is less than 0.
    pub across: Wheel,
    /// Whether the pointer's main button is down.
    pub held: bool,
    /// The time, in seconds.
    pub time: f64,
    /// What a frame takes, in seconds.
    pub step: f32,
    /// How wide and high the window is.
    pub size: (f32, f32),
    /// How often an accessibility tool has asked for the whole tree, where one is listening.
    pub listener: Option<u64>,
}

/// How far what is under the pointer is asked to move since the last frame, as the system says it and not
/// smoothed. Down the page is less than 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// In the lines that a wheel's notches stand for. A list glides over them.
    pub lines: f32,
    /// In logical units, where fingers move it. A list moves with them at once.
    pub points: f32,
}

impl Wheel {
    /// How many times as large what is under the pointer is to show, where the wheel turns with the key that a command is held
    /// with: up is larger. A line is a tenth, and 30 units are a line, as in pdf.js.
    pub fn zoom(self) -> f32 {
        1.1_f32.powf(self.lines + self.points / 30.0)
    }
}

/// One thing that happened.
#[derive(Clone, Debug)]
pub enum Event {
    /// A key went down, or goes on being held. One that types a letter is followed by its [`Event::Text`].
    Key(Press),
    /// Text was typed, or pasted.
    Text(String),
    /// Something for a field that only its backend understands.
    Own(Own),
    /// Tab, or with Shift.
    Tab {
        /// Whether it goes back.
        back: bool,
    },
    /// The system's own way to go back or forward among the places a person has been, as a browser has it: Alt with an
    /// arrow, a key or a mouse's button made for that, or a gesture.
    Travel {
        /// Whether it goes back.
        back: bool,
        /// Whether a key asked for it.
        by_key: bool,
    },
    /// The pointer moved.
    Moved(Point),
    /// The pointer's main button went down, or a finger.
    Down {
        /// Where.
        at: Point,
        /// Whether Shift is held.
        shift: bool,
        /// Whether it's a finger.
        touch: bool,
    },
    /// It went up.
    Up(Point),
    /// What is there is to show so many times as large, and stay there: the wheel turned with the key that a command is held
    /// with, or two fingers went apart.
    Zoom {
        /// How many times.
        by: f32,
        /// The pointer, or the middle between the fingers. Where that moved meanwhile, the wheel says how far, which comes after.
        at: Point,
    },
    /// The pointer left the window.
    Left,
    /// Whether the button is still down can't be known any more, such as since another window is in front, or a second
    /// [finger](crate::Fingers) came. What it did ends without a click.
    Lost,
    /// Files come from outside, by a drop or as the answer to [`Backend::pick`](crate::Backend::pick).
    Files(Files),
    /// An accessibility tool acts on a node.
    Asked(Action, NodeId),
    /// An accessibility tool asks for this value of a node, as of a slider.
    AskedValue(NodeId, f64),
}

/// Something that a backend keeps for its own field, such as Backspace, or text that is being composed. It comes
/// back to it in [`Backend::edit`](crate::Backend::edit), in its place among what was typed.
#[derive(Clone)]
pub struct Own(Arc<dyn Any + Send + Sync>);

impl Own {
    /// Wraps it.
    pub fn new(what: impl Any + Send + Sync) -> Self {
        Self(Arc::new(what))
    }

    /// What it is, for the backend that made it.
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }
}

impl fmt::Debug for Own {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Own")
    }
}

/// What the pointer does to a control that is shown as one that is dragged, while its button is down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    /// The button went down.
    Began {
        /// Where.
        at: Point,
        /// Whether Shift is held.
        shift: bool,
        /// How many times it did in a row here, up to 3. A finger held still is a second time, which
        /// selects a word.
        count: u32,
        /// Whether it's a finger's.
        finger: bool,
    },
    /// The pointer moved.
    Moved(Point),
    /// The button went up.
    Ended(Point),
}
