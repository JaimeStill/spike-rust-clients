//! The colors can be told apart.

use native_components::Theme;
use native_toolkit::Color;

fn luminance(color: Color) -> f32 {
    let [r, g, b] = [color.0, color.1, color.2].map(|part| {
        let part = f32::from(part) / 255.0;
        if part <= 0.040_45 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn colors_stand_out_from_what_is_behind_them() {
    for dark in [false, true] {
        let colors = Theme::new(dark).colors;
        let behind = [colors.background, colors.raised];
        for ink in [colors.text, colors.muted, colors.link, colors.danger] {
            for back in behind {
                assert!(contrast(ink, back) >= 4.5, "{ink:?} on {back:?}");
            }
        }
        // All that is selected is painted in the text's color.
        assert!(contrast(colors.text, colors.selection) >= 4.5);
        assert!(contrast(colors.on_accent, colors.accent) >= 4.5);
        assert!(contrast(colors.text, colors.hover) >= 4.5);
        for part in [colors.border, colors.accent] {
            assert!(contrast(part, colors.background) >= 3.0, "{part:?}");
        }
        for back in behind {
            assert!(
                contrast(colors.selection, back) >= 3.0,
                "{back:?}, selected"
            );
        }
    }
}
