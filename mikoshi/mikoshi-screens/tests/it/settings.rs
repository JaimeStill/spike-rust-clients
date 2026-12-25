//! The settings as a person uses them: each row a radio group by the idiom (WAI-ARIA APG), with the focus on its
//! checked option, which a tool reads with the row's name; Left and Right that wrap; and Up, Down and Tab from row to
//! row, as in the web client.

use crate::support::{Bare, folder, open, open_with, opening_in, silent, themes, themes_in};
use mikoshi_domain::time::Zone;
use mikoshi_screens::Screen;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::InDialog;
use mikoshi_state::settings::{SetName, Setting, Settings, TextSize};
use mikoshi_state::state::Start;
use native_catalog::Themes;
use native_headless::Window;
use native_toolkit::adapter::HeardNode;
use native_toolkit::contract::{Driver, Ink, Mark};
use native_toolkit::controls::aria::Role;
use native_toolkit::controls::{Key, Modifiers};
use native_toolkit::{Rect, Segment};

/// The node a tool is told has the focus, and the radio group it is in.
fn heard_focus(window: &Window<Screen<Bare>>) -> (HeardNode, Option<HeardNode>) {
    window.told(|heard| {
        let focus = heard.focus.unwrap_or_else(|| panic!("no focus told"));
        let node = heard.nodes.get(&focus).cloned();
        let node = node.unwrap_or_else(|| panic!("the focus is on a node not in the tree"));
        let mut groups = heard.nodes.values();
        let group = groups.find(|it| it.children.contains(&focus));
        let group = group.filter(|it| it.role == Role::RadioGroup);
        (node, group.cloned())
    })
}

/// The checked option a tool is told has the focus: its name, its group's, and its place in the group as a reader
/// hears it, as AccessKit's adapters read it: the option's place counted from 0, with 1 added, and the size from
/// the group.
fn checked_focus(window: &Window<Screen<Bare>>) -> (String, String, usize, usize) {
    let (node, group) = heard_focus(window);
    assert_eq!(node.role, Role::Radio, "{node:?}");
    assert_eq!(node.checked, Some(true), "{node:?}");
    let group = group.unwrap_or_else(|| panic!("{node:?} is in no radio group"));
    let place = (node.position, group.size);
    let (Some(at), Some(of)) = place else {
        panic!("{node:?} doesn't say where it stands in {group:?}");
    };
    assert_eq!(
        of,
        group.children.len(),
        "the size told is the group's options"
    );
    (
        node.label.as_deref().unwrap_or_default().to_owned(),
        group.label.as_deref().unwrap_or_default().to_owned(),
        at,
        of,
    )
}

fn press(window: &mut Window<Screen<Bare>>, key: Key) {
    window.press(key, Modifiers::NONE);
    window.frame();
    window.rest();
}

/// The settings' rows, by the names a person reads.
const ROWS: [&str; 6] = [
    "Color",
    "Scheme",
    "Space",
    "Type",
    "Code lines",
    "Text size",
];

#[test]
fn a_row_is_heard_by_its_checked_option_its_arrows_wrap_and_up_and_down_go_from_row_to_row() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    press(&mut window, Key::Char('s'));
    assert_eq!(window.app().focus(), Some(&Id::Dialog(InDialog::Palette)));
    let (name, group, at, of) = checked_focus(&window);
    assert_eq!((name.as_str(), group.as_str(), at), ("zen", "Color", 1));
    // Before the first comes the last, and after the last the first, by the letters too.
    for (back, on) in [(Key::Left, Key::Right), (Key::Char('h'), Key::Char('l'))] {
        press(&mut window, back);
        let (last, _, at, _) = checked_focus(&window);
        assert_eq!(at, of, "{last}");
        press(&mut window, on);
        assert_eq!(checked_focus(&window).0, "zen");
    }
    // Up at the first row and Down at the last stay there; between, each goes to the next, and chooses nothing.
    let chosen = window.app().app.state().settings().clone();
    for (back, on) in [(Key::Up, Key::Down), (Key::Char('k'), Key::Char('j'))] {
        press(&mut window, back);
        for row in ROWS {
            assert_eq!(checked_focus(&window).1, row);
            press(&mut window, on);
        }
        assert_eq!(checked_focus(&window).1, ROWS[5]);
        for _ in ROWS {
            press(&mut window, back);
        }
        assert_eq!(checked_focus(&window).1, ROWS[0]);
    }
    assert_eq!(window.app().app.state().settings(), &chosen);
    // Tab goes on to the next row, heard by its checked option.
    window.tab(false);
    window.frame();
    window.rest();
    let (name, group, ..) = checked_focus(&window);
    assert_eq!((name.as_str(), group.as_str()), ("system", "Scheme"));
}

/// The options of a row, as a tool is told them.
fn told_options(window: &Window<Screen<Bare>>, row: &str) -> Vec<String> {
    window.told(|heard| {
        let mut nodes = heard.nodes.values();
        let group =
            nodes.find(|it| it.role == Role::RadioGroup && it.label.as_deref() == Some(row));
        let group = group.unwrap_or_else(|| panic!("no group {row}"));
        let options = group.children.iter().filter_map(|id| heard.nodes.get(id));
        let labels = options.filter_map(|it| it.label.as_deref().map(str::to_owned));
        labels.collect()
    })
}

#[test]
fn the_rows_offer_what_the_web_client_s_do_in_its_order_and_words() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    press(&mut window, Key::Char('s'));
    for (row, options) in [
        ("Color", &["zen", "github", "catppuccin", "everforest"][..]),
        ("Scheme", &["system", "light", "dark"]),
        ("Space", &["regular", "compact"]),
        ("Type", &["mono", "sans"]),
        ("Code lines", &["wrap", "scroll"]),
    ] {
        assert_eq!(told_options(&window, row), options, "{row}");
    }
}

#[test]
fn a_click_on_an_arrow_beside_the_value_chooses_the_one_before_or_after() {
    for width in [1280.0, 390.0] {
        let mut window = open(Start::in_zone(Zone::UTC), silent, width);
        press(&mut window, Key::Char('s'));
        let scheme =
            |window: &Window<Screen<Bare>>| window.app().app.state().settings().scheme.label();
        // Right goes on from system to light and dark, and Left goes back.
        for (right, expected) in [(true, "light"), (true, "dark"), (false, "light")] {
            let row = Id::Dialog(InDialog::Scheme);
            let mut places = window.app().places();
            let place = places.find(|(id, ..)| **id == row).map(|(_, rect, _)| rect);
            drop(places);
            let row = place.unwrap_or_else(|| panic!("no row at {width}"));
            // Its arrows are the two paths drawn in it.
            let marks = window.app().marks().iter();
            let arrows = marks.filter_map(|mark| match mark {
                Mark::Path(path, ..) => path.segments().iter().find_map(|it| match it {
                    Segment::Move(at) if row.contains(*at) => Some(*at),
                    _ => None,
                }),
                _ => None,
            });
            let mut arrows: Vec<_> = arrows.collect();
            arrows.sort_by(|one, other| one.x.total_cmp(&other.x));
            let [left, on] = arrows[..] else {
                panic!("{arrows:?} at {width}");
            };
            let at = if right {
                on.moved(-3.0, 0.0)
            } else {
                left.moved(3.0, 0.0)
            };
            window.click(at);
            window.rest();
            assert_eq!(scheme(&window), expected, "at {width}");
        }
    }
}

/// A window this wide whose text is this large.
fn sized(width: f32, size: TextSize) -> Window<Screen<Bare>> {
    sized_with(width, size, themes())
}

/// The same, with these sets.
fn sized_with(width: f32, size: TextSize, themes: Themes) -> Window<Screen<Bare>> {
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default().with(Setting::TextSize(size));
    open_with(start, silent, width, themes)
}

/// A person's folder of palettes with long names, more than the dialog shows at once at the largest text.
fn many_palettes() -> std::path::PathBuf {
    let folder = folder("many-palettes");
    for number in 0..24 {
        let name = format!("a-palette-of-mine-whose-name-runs-on-{number:02}.toml");
        std::fs::write(folder.join(name), "format = 1\nextends = \"zen\"\n")
            .unwrap_or_else(|it| panic!("{it}"));
    }
    folder
}

/// The dialog's sheet, as drawn.
fn sheet(window: &Window<Screen<Bare>>) -> Rect {
    let mut places = window.app().places();
    let sheet = places.find(|(id, ..)| **id == Id::Region(Region::Dialog));
    sheet.map_or_else(|| panic!("no dialog"), |(_, rect, _)| rect)
}

/// Each letter drawn on the dialog, after its sheet, that starts outside its inside, where its edge leaves room.
/// Those scrolled out of its view aren't drawn.
fn letters_past_the_edge(window: &Window<Screen<Bare>>) -> Vec<char> {
    let sheet = sheet(window);
    let inside = sheet.inset(EDGE, EDGE);
    let outs = window.screen().into_iter();
    let mut on_it = outs.skip_while(|out| !matches!(out.what, Ink::Fill(rect, _) if rect == sheet));
    let mut past = Vec::new();
    on_it
        .next()
        .unwrap_or_else(|| panic!("the sheet isn't drawn"));
    for out in on_it {
        let Ink::Letters(letters) = out.what else {
            continue;
        };
        for (letter, at) in &letters.all {
            if out.clip.contains(*at) && (at.x < inside.left || at.x >= inside.right) {
                past.extend(*letter);
            }
        }
    }
    past
}

/// The ring around what has the keyboard, wherever it is cut by what it is drawn in.
fn ring_is_cut(window: &Window<Screen<Bare>>) -> Option<(Rect, Rect)> {
    let rings = window
        .screen()
        .into_iter()
        .filter_map(|out| match out.what {
            Ink::Edge(rect, width, _) if width >= 2.0 => Some((rect, out.clip)),
            _ => None,
        });
    let is_within = |(rect, clip): &(Rect, Rect)| {
        rect.left >= clip.left - 0.5
            && rect.top >= clip.top - 0.5
            && rect.right <= clip.right + 0.5
            && rect.bottom <= clip.bottom + 0.5
    };
    rings.into_iter().find(|it| !is_within(it))
}

/// How far in from the sheet's edge its text keeps: the least of the shipped spaces.
const EDGE: f32 = 6.0;

#[test]
fn nothing_in_the_settings_is_cut_or_touches_the_edge_at_any_text_size() {
    for width in [1280.0, 390.0] {
        for &size in TextSize::ALL {
            let mut window = sized(width, size);
            press(&mut window, Key::Char('s'));
            // From the top to the bottom of its body, a group at a time.
            for _ in 0..12 {
                let past = letters_past_the_edge(&window);
                assert_eq!(past, [' '; 0], "at {width} and {size:?}");
                window.tab(false);
                window.frame();
                window.rest();
            }
        }
    }
}

/// The lines each of these names is drawn on, by its letters' baselines, wherever it is drawn whole.
fn lines_of(window: &Window<Screen<Bare>>, names: &[&str]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for out in window.screen() {
        let Ink::Letters(letters) = out.what else {
            continue;
        };
        let text: String = letters
            .all
            .iter()
            .filter_map(|(letter, _)| *letter)
            .collect();
        let text: String = text.split_whitespace().collect();
        if names.iter().any(|name| name.replace(' ', "") == text) {
            let mut lines: Vec<u32> = letters.all.iter().map(|(_, at)| at.y.to_bits()).collect();
            lines.dedup();
            found.push((text, lines.len()));
        }
    }
    found
}

#[test]
fn a_name_that_fits_on_one_line_is_not_broken() {
    let names = ["zen", "regular", "Code lines", "Nightly build", "Keyboard"];
    for width in [1280.0, 390.0] {
        for &size in TextSize::ALL {
            let mut window = sized(width, size);
            press(&mut window, Key::Char('s'));
            let lines = lines_of(&window, &names);
            assert!(!lines.is_empty(), "none of {names:?} is drawn");
            for (name, count) in lines {
                assert_eq!(count, 1, "{name} at {width}, {size:?}");
            }
        }
    }
}

#[test]
fn the_focus_stays_in_view_as_each_choice_is_made_at_every_text_size() {
    let many = many_palettes();
    for width in [1280.0, 390.0] {
        for &size in TextSize::ALL {
            the_focus_stays_in_view(sized(width, size), 8, &format!("at {width}, from {size:?}"));
        }
    }
    // A group taller than the view: its chosen option is what is brought into it.
    let window = sized_with(390.0, TextSize::Largest, themes_in(many));
    the_focus_stays_in_view(window, 30, "among many palettes");
}

/// Goes through each group, and each of its options in turn and round to the first, and sees the focus in view.
fn the_focus_stays_in_view(mut window: Window<Screen<Bare>>, options: usize, case: &str) {
    press(&mut window, Key::Char('s'));
    let mut seen = Vec::new();
    while let Some(Id::Dialog(control)) = window.app().focus().cloned()
        && !seen.contains(&control)
    {
        seen.push(control.clone());
        // The text size's grows the dialog as it goes.
        // The warnings scroll under their ring as Down moves them, where a palette has them; the rest choose with Right.
        let key = if control == InDialog::Warnings {
            Key::Down
        } else {
            Key::Right
        };
        for _ in 0..options {
            assert_eq!(ring_is_cut(&window), None, "{control:?} {case}");
            press(&mut window, key);
        }
        window.tab(false);
        window.frame();
        window.rest();
    }
    assert!(
        seen.contains(&InDialog::TextSize) && seen.contains(&InDialog::Shortcuts),
        "{seen:?}"
    );
}

/// A person's palette whose text is pale: it fails the check, and is still used.
const PALE: &str = "format = 1\nextends = \"zen\"\n[light]\nink = \"#9a9a9a\"\nmuted = \"#b0b0b0\"\n[dark]\nink = \"#555555\"\n";

#[test]
fn a_person_s_palette_lists_each_warning_in_the_settings_and_the_notice_counts_them() {
    let folder = folder("pale");
    std::fs::write(folder.join("pale.toml"), PALE).unwrap_or_else(|it| panic!("{it}"));
    let themes = themes_in(folder.clone());
    let listed = themes
        .catalog()
        .get("pale")
        .map(|it| (it.added, it.findings));
    let (added, count) = listed.unwrap_or_else(|| panic!("pale isn't listed"));
    let kept = count - added;
    assert!(added > 0 && kept > 0, "pale adds to zen's, and keeps them");
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default().with(Setting::Palette(SetName::new("pale")));
    for width in [1280.0, 390.0] {
        let mut window = open_with(start.clone(), silent, width, themes_in(folder.clone()));
        // The notice says how many it adds, a sentence, and leads to the settings.
        let notices = window.app().app.state().notices().iter();
        let said: Vec<_> = notices.map(|(_, it)| it.text.clone()).collect();
        assert_eq!(
            said,
            [format!("pale adds {added} warnings, listed in Settings.")]
        );
        press(&mut window, Key::Char('s'));
        let lines = listed_warnings(&window, "pale");
        let lines: Vec<&str> = lines.lines().collect();
        assert_eq!(lines.len(), added + 2, "{lines:#?}");
        assert!(
            lines[0].starts_with(&format!("pale adds {added} warnings")),
            "{lines:#?}"
        );
        // Its own in full, then a count of those it keeps of zen's.
        let own = &lines[1..=added];
        assert!(
            own.iter()
                .all(|it| it.starts_with("Light: ") || it.starts_with("Dark: "))
        );
        assert_eq!(
            lines[added + 1],
            format!("It keeps {kept} warnings of zen's, not listed.")
        );
        // A failing pair names its two tokens, the contrast it has and the least it needs.
        assert!(
            own.contains(&"Light: ink on bg: contrast 2.43:1, needs 4.5:1."),
            "{own:#?}"
        );
        assert!(lines.iter().all(|it| it.ends_with('.')), "{lines:#?}");
        let place = window
            .app()
            .places()
            .find(|(id, ..)| **id == Id::Dialog(InDialog::Warnings));
        assert!(place.is_some(), "the warnings aren't drawn at {width}");
        assert_eq!(letters_past_the_edge(&window), [' '; 0], "at {width}");
    }
}

/// The warnings of a palette as a tool reads them in the settings: a stop named for them, which they describe.
fn listed_warnings(window: &Window<Screen<Bare>>, palette: &str) -> String {
    let listed = window.told(|heard| {
        let name = format!("Warnings of {palette}");
        let mut nodes = heard.nodes.values();
        let listed = nodes.find(|it| it.label.as_deref() == Some(name.as_str()));
        listed.and_then(|it| it.description.as_deref().map(str::to_owned))
    });
    listed.unwrap_or_else(|| panic!("the warnings aren't in the tree"))
}

#[test]
fn tab_reaches_the_warnings_and_shows_their_first_line_at_the_largest_text_and_the_narrow_width() {
    let folder = folder("pale-keys");
    std::fs::write(folder.join("pale.toml"), PALE).unwrap_or_else(|it| panic!("{it}"));
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default()
        .with(Setting::Palette(SetName::new("pale")))
        .with(Setting::TextSize(TextSize::Largest));
    let mut window = open_with(start, silent, 390.0, themes_in(folder));
    press(&mut window, Key::Char('s'));
    let warnings = Id::Dialog(InDialog::Warnings);
    for _ in 0..8 {
        if window.app().focus() == Some(&warnings) {
            break;
        }
        window.tab(false);
        window.frame();
        window.rest();
    }
    assert_eq!(window.app().focus(), Some(&warnings));
    // Its first line is brought into the dialog's view.
    let shown = window.screen().into_iter().any(|out| {
        let Ink::Letters(letters) = out.what else {
            return false;
        };
        let inside = letters.all.iter().filter(|(_, at)| out.clip.contains(*at));
        let text: String = inside.filter_map(|(letter, _)| *letter).collect();
        text.split_whitespace()
            .collect::<String>()
            .starts_with("paleadds")
    });
    assert!(shown, "the warnings' first line isn't in view");
}

#[test]
fn a_palette_that_only_extends_zen_adds_no_warnings_and_lists_zen_s_apart() {
    let folder = folder("same");
    let same = "format = 1\nextends = \"zen\"\n";
    std::fs::write(folder.join("same.toml"), same).unwrap_or_else(|it| panic!("{it}"));
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default().with(Setting::Palette(SetName::new("same")));
    let mut window = open_with(start, silent, 1280.0, themes_in(folder));
    assert!(
        window.app().app.state().notices().is_empty(),
        "nothing it caused to tell of"
    );
    press(&mut window, Key::Char('s'));
    let labels = told_options(&window, "Color");
    assert!(labels.contains(&"same (yours)".to_owned()), "{labels:?}");
    let listed = listed_warnings(&window, "same");
    let lines: Vec<&str> = listed.lines().collect();
    assert_eq!(lines[0], "same adds no warnings to those of zen.");
    assert!(lines[1].starts_with("It keeps "), "{listed}");
}

#[test]
fn a_shipped_palette_lists_no_warnings() {
    let mut window = open(Start::in_zone(Zone::UTC), silent, 1280.0);
    press(&mut window, Key::Char('s'));
    let place = window
        .app()
        .places()
        .find(|(id, ..)| **id == Id::Dialog(InDialog::Warnings));
    assert!(place.is_none());
    assert!(window.app().app.state().notices().is_empty());
}

/// A line that comes out: its letters, without spaces, how high its baseline is and its letters are, what of the window it
/// shows in, and whether all of it does.
struct Shown {
    text: String,
    at: f32,
    size: f32,
    clip: Rect,
    is_whole: bool,
}

/// The lines that come out, in order.
fn shown_lines(window: &Window<Screen<Bare>>) -> Vec<Shown> {
    let lines = window.screen().into_iter().filter_map(|out| {
        let Ink::Letters(letters) = out.what else {
            return None;
        };
        let text: String = letters
            .all
            .iter()
            .filter_map(|(letter, _)| *letter)
            .collect();
        let text: String = text.split_whitespace().collect();
        Some(Shown {
            text,
            at: letters.all.first()?.1.y,
            size: letters.size,
            clip: out.clip,
            is_whole: letters.all.iter().all(|(_, at)| out.clip.contains(*at)),
        })
    });
    lines.collect()
}

#[test]
fn the_keyboard_alone_scrolls_the_warnings_to_their_last_line_at_the_largest_text_and_the_narrow_width()
 {
    let folder = folder("pale-scroll");
    std::fs::write(folder.join("pale.toml"), PALE).unwrap_or_else(|it| panic!("{it}"));
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default()
        .with(Setting::Palette(SetName::new("pale")))
        .with(Setting::TextSize(TextSize::Largest));
    let mut window = open_with(start, silent, 390.0, themes_in(folder));
    press(&mut window, Key::Char('s'));
    let warnings = Id::Dialog(InDialog::Warnings);
    for tabs in 0.. {
        if window.app().focus() == Some(&warnings) {
            break;
        }
        assert!(
            matches!(window.app().focus(), Some(Id::Dialog(_))) && tabs < 20,
            "Tab never comes to the warnings, or leaves the dialog"
        );
        window.tab(false);
        window.frame();
        window.rest();
    }
    // The last added warning is the line before the count of those kept, the list's last.
    let is_at_end = |window: &Window<Screen<Bare>>| {
        let lines = shown_lines(window);
        let last = lines.iter().rfind(|it| it.text.starts_with("Itkeeps"));
        last.is_some_and(|last| {
            // The line right above it, in the same part of the window.
            let is_above = |it: &&Shown| {
                it.clip == last.clip
                    && (last.size * 0.5..last.size * 3.0).contains(&(last.at - it.at))
            };
            let mut above = lines.iter().filter(is_above);
            last.is_whole && above.any(|it| it.is_whole)
        })
    };
    assert!(
        !is_at_end(&window),
        "the whole list shows at once: nothing to scroll"
    );
    let mut presses = 0;
    while !is_at_end(&window) {
        presses += 1;
        assert!(presses <= 40, "Page Down never reaches the last warning");
        press(&mut window, Key::PageDown);
        // The ring stays on the part that shows.
        assert_eq!(ring_is_cut(&window), None, "after {presses} Page Down");
    }
    assert_eq!(
        window.app().focus(),
        Some(&warnings),
        "the focus stays on the warnings"
    );
    // Home goes back to the settings' top, as in any part that scrolls, and End to the warnings' last line. Space goes
    // on by a page, and with Shift back.
    let theme = |window: &Window<Screen<Bare>>| {
        let mut places = window.app().places();
        let heading = places.find(|(id, ..)| **id == Id::Region(Region::Theme));
        heading.map(|(_, rect, _)| rect.top)
    };
    press(&mut window, Key::Home);
    let top = theme(&window);
    assert!(top.is_some_and(|it| it > 0.0), "{top:?}");
    press(&mut window, Key::Space);
    assert!(theme(&window) < top);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    window.press(Key::Space, shift);
    window.rest();
    assert_eq!(theme(&window), top);
    assert!(!is_at_end(&window));
    press(&mut window, Key::End);
    assert!(is_at_end(&window));
    // The text, clipped to its ring's inside, keeps clear of it: more than the ring's stroke from its left.
    let ring = window.screen().into_iter().find_map(|out| match out.what {
        Ink::Edge(rect, width, _) if width >= 2.0 => Some((rect, width)),
        _ => None,
    });
    let (ring, stroke) = ring.unwrap_or_else(|| panic!("the warnings have no ring"));
    let starts = window
        .screen()
        .into_iter()
        .filter_map(|out| match out.what {
            Ink::Letters(letters) if out.clip.left >= ring.left && out.clip.right <= ring.right => {
                letters.all.first().map(|it| it.1.x)
            }
            _ => None,
        });
    let starts: Vec<f32> = starts.collect();
    assert!(!starts.is_empty());
    for x in starts {
        assert!(
            x >= ring.left + stroke + 2.0,
            "a line starts at {x}, against the ring at {}",
            ring.left
        );
    }
    // Page Up goes back from it.
    press(&mut window, Key::PageUp);
    assert!(!is_at_end(&window));
}

#[test]
fn a_palette_naming_nothing_to_extend_is_told_what_it_keeps_of_zen_not_of_default() {
    let folder = folder("alone");
    let alone = "format = 1\n[light]\nink = \"#9a9a9a\"\n";
    std::fs::write(folder.join("alone.toml"), alone).unwrap_or_else(|it| panic!("{it}"));
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default().with(Setting::Palette(SetName::new("alone")));
    let mut window = open_with(start, silent, 1280.0, themes_in(folder));
    press(&mut window, Key::Char('s'));
    let listed = listed_warnings(&window, "alone");
    let last = listed.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("It keeps ") && last.ends_with(" warnings of zen's, not listed."),
        "{listed}"
    );
}

#[test]
fn a_palette_s_label_its_list_and_its_notice_count_the_same_warnings_and_a_missing_parent_is_said_plainly()
 {
    let folder = folder("orphan");
    let orphan = PALE.replace("extends = \"zen\"", "extends = \"gone\"");
    std::fs::write(folder.join("orphan.toml"), orphan).unwrap_or_else(|it| panic!("{it}"));
    let mut start = Start::in_zone(Zone::UTC);
    start.left.settings = Settings::default().with(Setting::Palette(SetName::new("orphan")));
    let mut window = open_with(start, silent, 1280.0, themes_in(folder));
    press(&mut window, Key::Char('s'));
    let listed = listed_warnings(&window, "orphan");
    let lines: Vec<&str> = listed.lines().collect();
    let first = lines.first().copied().unwrap_or_default();
    let count: usize = first
        .strip_prefix("orphan adds ")
        .and_then(|it| it.split(' ').next())
        .and_then(|it| it.parse().ok())
        .unwrap_or_else(|| panic!("{listed}"));
    let own = lines
        .iter()
        .filter(|it| it.starts_with("Light: ") || it.starts_with("Dark: "));
    assert_eq!(own.count(), count, "{listed}");
    assert_eq!(
        lines[1], "It extends gone, which is missing, so zen stands in for it.",
        "{listed}"
    );
    // The label counts the warnings the list does; the missing parent is a notice of its own.
    let label = window.told(|heard| {
        let mut nodes = heard.nodes.values();
        let label = nodes.find_map(|it| {
            it.label
                .as_deref()
                .filter(|label| label.starts_with("orphan ("))
        });
        label.map(str::to_owned)
    });
    assert_eq!(
        label.as_deref(),
        Some(format!("orphan (yours, {count} warnings, 1 notice)").as_str())
    );
    let notices = window.app().app.state().notices().iter();
    let said: Vec<_> = notices.map(|(_, it)| it.text.clone()).collect();
    let counted = format!("orphan adds {count} warnings, listed in Settings.");
    assert!(said.iter().any(|it| it.contains(&counted)), "{said:#?}");
}

#[test]
fn the_text_size_chosen_is_the_size_the_screen_s_text_is_drawn_at() {
    for &size in TextSize::ALL {
        let window = sized(1280.0, size);
        let mut sizes: Vec<f32> = Vec::new();
        for out in window.screen() {
            if let Ink::Letters(letters) = out.what {
                sizes.push(letters.size);
            }
        }
        assert!(
            sizes.contains(&size.pixels()),
            "{size:?} at {} px, drawn at {sizes:?}",
            size.pixels()
        );
    }
}

#[test]
fn the_system_s_scheme_shows_at_once_where_it_is_chosen_and_changes_nothing_where_another_is() {
    use mikoshi_state::settings::Scheme as Chosen;
    use native_components::tokens::Scheme;
    let mut start = Start::in_zone(Zone::UTC);
    for (chosen, shown) in [
        (Chosen::System, [true, false, true]),
        (Chosen::Light, [false; 3]),
        (Chosen::Dark, [true; 3]),
    ] {
        start.left.settings = Settings::default().with(Setting::Scheme(chosen));
        let mut window = open(start.clone(), silent, 1280.0);
        for (scheme, is_dark) in [Scheme::Dark, Scheme::Light, Scheme::Dark]
            .into_iter()
            .zip(shown)
        {
            window.app_mut().app.prefer(scheme);
            window.frame();
            let theme = window.app().app.theme();
            assert_eq!(theme.dark, is_dark, "{chosen:?} under {scheme:?}");
        }
    }
}

#[test]
fn a_named_scheme_stands_in_for_the_system_s_from_the_first_frame_and_no_other_name_does() {
    use mikoshi_screens::scheme_named;
    use native_components::tokens::Scheme;
    assert_eq!(scheme_named(None), Ok(None));
    assert!(scheme_named(Some("dusk")).is_err());
    for (name, scheme, is_dark) in [
        ("light", Scheme::Light, false),
        ("dark", Scheme::Dark, true),
    ] {
        assert_eq!(scheme_named(Some(name)), Ok(Some(scheme)));
        let window = opening_in(Start::in_zone(Zone::UTC), silent, 1280.0, themes(), scheme);
        assert_eq!(window.app().app.theme().dark, is_dark, "{name}");
    }
}

/// Where a text on the screen breaks within a word, of every text there is.
fn broken_words(window: &Window<Screen<Bare>>) -> Vec<(String, usize)> {
    let texts = window.app().marks().iter().filter_map(|mark| match mark {
        Mark::Text(it) => Some(it),
        _ => None,
    });
    let mut broken = Vec::new();
    for text in texts {
        let starts = text.lines.iter().skip(1);
        for start in starts.filter_map(|line| Some(line.stops.first()?.0)) {
            let before = text.text[..start].chars().next_back();
            // After a hyphen or a slash in running words is a place to break too; no name or cell here has one.
            if before.is_some_and(char::is_alphanumeric) {
                broken.push((text.text.clone(), start));
            }
        }
    }
    broken
}

#[test]
fn no_word_of_the_settings_or_the_help_is_broken_at_the_largest_text_and_390_px() {
    // At 320 px the settings' picture has no room for the longest word of each column of its table.
    for (width, key) in [(390.0, 's'), (390.0, '?'), (320.0, '?')] {
        let mut window = sized(width, TextSize::Largest);
        // All that is in the dialog's body shows, so that all of it is looked at.
        window.resize((width, 2400.0));
        press(&mut window, Key::Char(key));
        assert_eq!(broken_words(&window), [], "{key} at {width}");
        // The title makes that room without going under Close, or taking it off the sheet.
        let place = |id| {
            let mut places = window.app().places();
            let found = places
                .find(|(own, ..)| **own == id)
                .map(|(_, rect, _)| rect);
            found.unwrap_or_else(|| panic!("no {id:?}"))
        };
        let (title, close) = (InDialog::Top, InDialog::Close);
        let (title, close) = (place(Id::Dialog(title)), place(Id::Dialog(close)));
        let both = title.cut(&close);
        assert!(
            both.width() < 0.5 || both.height() < 0.5,
            "{title:?} {close:?}"
        );
        let whole = window.app().whole(&Id::Dialog(InDialog::Close));
        assert!(whole.is_some_and(|it| it.right < sheet(&window).right));
    }
}
