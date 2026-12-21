//! No screen of the demonstration names a color: each reads the theme's tokens, as the components' own test
//! (`native/native-components/tests/literals.rs`) holds the components to, by the same lint. Its modules that only
//! tests compile are passed over, since a test compares what was drawn with what the sets resolve.

use std::fs;
use std::path::{Path, PathBuf};

/// The demonstration's source files, but the modules that only tests compile.
fn sources() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let main = fs::read_to_string(root.join("lib.rs")).unwrap_or_else(|e| panic!("{e}"));
    let tested: Vec<String> = main
        .split("#[cfg(test)]\nmod ")
        .skip(1)
        .filter_map(|rest| rest.split(';').next())
        .map(|name| format!("{name}.rs"))
        .collect();
    let mut found = Vec::new();
    let mut folders = vec![root];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)
            .unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
            .flatten()
        {
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs") && !tested.iter().any(|t| t == name) {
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
fn no_screen_of_the_demonstration_names_a_color() {
    let sources = sources();
    assert!(sources.len() > 5, "{sources:?}");
    let mut named = Vec::new();
    for path in sources {
        let text = fs::read_to_string(&path).unwrap();
        for (line, code) in colors_named(&text) {
            named.push(format!("{}:{line}: {code}", path.display()));
        }
    }
    assert!(named.is_empty(), "{named:#?}");
}
