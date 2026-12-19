//! The room the system's bars, the cutout, and the on-screen keyboard take from the window.

use eframe::egui::{SafeAreaInsets, epaint::MarginF32};
use winit::platform::android::activity::{AndroidApp, InsetType};

/// The insets in pixels: left, top, right, bottom.
pub fn pixels(app: &AndroidApp) -> [i32; 4] {
    for kind in [
        InsetType::SystemBars,
        InsetType::StatusBars,
        InsetType::DisplayCutout,
        InsetType::Ime,
    ] {
        log::info!("{:?}", app.window_insets(kind));
    }
    [
        InsetType::SystemBars,
        InsetType::DisplayCutout,
        InsetType::Ime,
    ]
    .into_iter()
    .filter_map(|kind| app.window_insets(kind))
    .fold([0; 4], |most, rect| {
        [
            most[0].max(rect.left),
            most[1].max(rect.top),
            most[2].max(rect.right),
            most[3].max(rect.bottom),
        ]
    })
}

/// The insets in egui's points.
pub fn safe_area(app: &AndroidApp, pixels_per_point: f32) -> SafeAreaInsets {
    let [left, top, right, bottom] = pixels(app).map(|side| side as f32 / pixels_per_point);
    SafeAreaInsets(MarginF32 {
        left,
        right,
        top,
        bottom,
    })
}
