//! No component and no screen of the demonstration names a color: each reads the theme's tokens.
//! Only the theme (`native/native-components/src/theme.rs`), which makes every color from a resolved set,
//! may. A color can be made only by `Color::new` or `Color::rgba`, since the toolkit keeps its parts
//! private, so this finds each: by those names, by a renamed import of `Color`, or by a
//! `#rrggbb`. It holds colors alone; spaces and sizes in pixels are not checked here. The
//! demonstration's test modules are passed over, since a test compares what was drawn with what
//! the sets resolve.

use std::fs;
use std::path::{Path, PathBuf};

/// The source files to hold to it: every one of the components and of the demonstration, but the
/// theme and the demonstration's modules that only tests compile.
fn sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let demo = root.join("../mikoshi/native-demo/src");
    let main = fs::read_to_string(demo.join("lib.rs")).unwrap_or_default();
    let tested: Vec<String> = main
        .split("#[cfg(test)]\nmod ")
        .skip(1)
        .filter_map(|rest| rest.split(';').next())
        .map(|name| format!("{name}.rs"))
        .collect();
    let mut found = Vec::new();
    let mut folders = vec![root.join("native-components/src"), demo];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs")
                && path != root.join("native-components/src/theme.rs")
                && !tested.iter().any(|t| t == name)
            {
                found.push(path);
            }
        }
    }
    found
}

/// Each place in `text` that names a color: `Color::new(`, `Color::rgba(`, `Color(` as a value, a
/// renamed import of `Color`, or a `#rrggbb`.
fn colors_named(text: &str) -> Vec<(usize, String)> {
    let mut named = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        let bytes = code.as_bytes();
        let mut hit = code.contains("Color::new(")
            || code.contains("Color::rgba(")
            || code.contains("Color as ");
        for (at, _) in code.match_indices("Color(") {
            let before = at.checked_sub(1).map(|b| bytes[b]);
            hit |= !before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_');
        }
        for (at, _) in code.match_indices('#') {
            let hex = code.get(at + 1..at + 7).unwrap_or_default();
            hit |= hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        }
        if hit {
            named.push((index + 1, line.trim().to_owned()));
        }
    }
    named
}

#[test]
fn no_component_or_screen_names_a_color() {
    let sources = sources();
    assert!(sources.len() > 10, "{sources:?}");
    let mut named = Vec::new();
    for path in sources {
        let text = fs::read_to_string(&path).unwrap_or_default();
        for (line, code) in colors_named(&text) {
            named.push(format!("{}:{line}: {code}", path.display()));
        }
    }
    assert!(named.is_empty(), "{named:#?}");
}

#[test]
fn the_lint_sees_each_way_of_naming_a_color() {
    for named in [
        "let red = Color::new(255, 0, 0);",
        "const SHADE: Color = Color(0, 0, 0, 110);",
        "let ink = \"#16181d\";",
        "let shade = Color::rgba(0, 0, 0, 110);",
        "use native_toolkit::{Color as Paint};",
    ] {
        assert_eq!(colors_named(named).len(), 1, "{named}");
    }
    for clean in [
        "fn fill(color: Color)",
        "let ink = theme.ink; // not #16181d",
        "let ok = OkColor(1);",
    ] {
        assert_eq!(colors_named(clean), [], "{clean}");
    }
}
