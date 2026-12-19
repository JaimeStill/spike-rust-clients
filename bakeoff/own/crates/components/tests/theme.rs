//! The colors can be told apart, by the WCAG's measure of contrast.

use own_components::Theme;

fn contrast(a: peniko::Color, b: peniko::Color) -> f32 {
    let light = |color: peniko::Color| color.discard_alpha().relative_luminance();
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[test]
fn every_color_stands_out_from_what_is_behind_it() {
    for theme in [Theme::LIGHT, Theme::DARK] {
        for back in [theme.page, theme.raised] {
            for ink in theme.text() {
                let found = contrast(ink, back);
                assert!(found >= 4.5, "text {ink:?} on {back:?}: {found}");
            }
            for (name, color) in [
                ("the focus ring", theme.accent),
                ("the selection", theme.selection),
                ("a field's edge", theme.edge),
            ] {
                let found = contrast(color, back);
                assert!(found >= 3.0, "{name} on {back:?}: {found}");
            }
        }
        assert!(contrast(theme.selected(), theme.selection) >= 4.5);
        assert!(contrast(theme.selected(), theme.accent) >= 4.5);
    }
}
