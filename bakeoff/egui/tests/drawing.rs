//! The sample drawn through wgpu, without a window, by whatever adapter the machine has.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use bakeoff_egui::model::screen::Screen;
use bakeoff_egui::ui::{Options, Sample};
use eframe::egui::{Rect, Theme, vec2};
use eframe::egui_wgpu::WgpuSetup;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::io::Write;
use std::sync::Arc;

/// The harness's own setup, which prefers a software adapter. It names the one it takes.
fn setup() -> WgpuSetup {
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    if let WgpuSetup::CreateNew(new) = &mut setup {
        let choose = new.native_adapter_selector.take().unwrap();
        new.native_adapter_selector = Some(Arc::new(move |adapters, surface| {
            let chosen = choose(adapters, surface)?;
            // Written past the test runner's capture, so that CI's log shows it.
            writeln!(std::io::stderr(), "drawn by {:?}", chosen.get_info()).unwrap();
            Ok(chosen)
        }));
    }
    setup
}

fn dark_pixels(image: &image::RgbaImage, area: Rect) -> usize {
    let dark = |x, y| image.get_pixel(x, y).0[..3].iter().all(|part| *part < 100);
    let (left, right) = (area.left() as u32, area.right() as u32);
    let (top, bottom) = (area.top() as u32, area.bottom() as u32);
    (top..bottom)
        .flat_map(|y| (left..right).map(move |x| (x, y)))
        .filter(|(x, y)| dark(*x, *y))
        .count()
}

#[test]
fn the_sample_draws_its_text() {
    let options = Options {
        screen: Screen::Main,
        theme: Some(Theme::Light),
        blink: false,
        system_fonts_only: false,
        locale: None,
        hold: None,
        earlier: 0,
        split: false,
        skip: false,
        measure: None,
    };
    let mut harness = Harness::builder()
        .with_size(vec2(1280.0, 720.0))
        .with_theme(Theme::Light)
        .allow_missing_glyphs()
        .wgpu_setup(setup())
        .build_eframe(|creation| Sample::new(&creation.egui_ctx, options));
    harness.run_steps(5);
    let heading = harness.get_by_label("Retention of shipment records").rect();
    let image = harness.render().unwrap();
    assert_eq!((image.width(), image.height()), (1280, 720));
    let dark = dark_pixels(&image, heading);
    let all = (heading.width() * heading.height()) as usize;
    assert!(
        dark * 100 > all * 5,
        "the heading has {dark} dark pixels of {all}"
    );
    assert!(
        dark * 100 < all * 50,
        "the heading has {dark} dark pixels of {all}"
    );
}
