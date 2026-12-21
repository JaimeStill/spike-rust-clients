//! SettingsFile survive other windows, other versions, and damage.

#[cfg(test)]
mod support;

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use native_sdk::error::Error;
use native_sdk::folders::{Folders, System};
use native_sdk::settings::{SettingsFile, Values};
use support::saving::names;
use support::{folder, runtime};

#[test]
fn a_change_keeps_what_it_does_not_name() {
    let path = folder("settings-kept").join("deep/settings.json");
    let runtime = runtime();
    let settings = SettingsFile::at(&path);
    assert_eq!(settings.read_now(), Ok(Values::default()));
    let one = Values::default().with("palette", "zen").with("wide", true);
    runtime.block_on(settings.change(one)).unwrap();
    let newer = r#"{"palette":"zen","from_a_newer_version":{"b":[1]},"wide":true}"#;
    fs::write(&path, newer).unwrap();

    let held = runtime.block_on(settings.change(Values::default().with("palette", "github")));
    let held = held.unwrap();
    assert_eq!(held.get("palette"), Some("github".to_owned()));
    assert_eq!(runtime.block_on(settings.read()).as_ref(), Ok(&held));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("from_a_newer_version"), "{text}");
    assert_eq!(held.get::<bool>("wide"), Some(true));
    assert_eq!(held.get::<bool>("palette"), None, "it isn't a truth value");
    assert_eq!(held.get::<bool>("none"), None);
}

#[test]
fn many_windows_that_write_at_once_all_keep_their_own() {
    let path = folder("settings-raced").join("settings.json");
    std::thread::scope(|scope| {
        for window in 0..8 {
            let path = &path;
            scope.spawn(move || {
                let (runtime, settings) = (runtime(), SettingsFile::at(path));
                for round in 0..10 {
                    let name = format!("window {window}");
                    let change = Values::default().with(&name, round).with("last", window);
                    runtime.block_on(settings.change(change)).unwrap();
                }
            });
        }
    });
    let values = SettingsFile::at(&path).read_now().unwrap();
    for window in 0..8 {
        assert_eq!(values.get(&format!("window {window}")), Some(9), "{window}");
    }
    assert!(values.get::<u32>("last").is_some());
}

#[test]
fn a_damaged_file_counts_as_empty_and_is_put_aside() {
    for (index, damaged) in [
        &b"{\"palette\":\"ze"[..],
        b"[1]",
        b"",
        b"\xFF",
        &[b' '; 2 << 20],
    ]
    .into_iter()
    .enumerate()
    {
        let folder = folder(&format!("settings-damaged-{index}"));
        let path = folder.join("settings.json");
        fs::write(&path, damaged).unwrap();
        let settings = SettingsFile::at(&path);
        let read = settings.read_now().unwrap();
        assert!(read.is_damaged(), "{index}");
        assert_eq!(read.get::<String>("palette"), None);
        assert_eq!(fs::read(&path).unwrap(), damaged, "reading changes nothing");

        let change = Values::default().with("palette", "zen");
        let held = runtime().block_on(settings.change(change)).unwrap();
        assert!(!held.is_damaged());
        assert_eq!(settings.read_now(), Ok(held));
        assert_eq!(fs::read(path.with_extension("damaged")).unwrap(), damaged);
    }
}

#[test]
fn what_a_crash_left_half_written_goes_with_the_next_change() {
    let folder = folder("settings-left");
    let settings = SettingsFile::at(folder.join("settings.json"));
    let others = [
        ".other.json.1-1.part",
        ".settings.json.my notes.part",
        "settings.json.1-1.part",
    ];
    for name in [".settings.json.7-1.part", ".settings.json.7-99-1.part"]
        .iter()
        .chain(&others)
    {
        fs::write(folder.join(name), "{").unwrap();
    }
    let change = Values::default().with("a", 1);
    runtime().block_on(settings.change(change)).unwrap();
    let mut left = others.map(str::to_owned).to_vec();
    left.extend(["settings.json", "settings.lock"].map(str::to_owned));
    left.sort();
    assert_eq!(names(&folder), left);
}

#[test]
fn what_cannot_be_written_says_so() {
    let folder = folder("settings-refused");
    fs::write(folder.join("file"), "").unwrap();
    let settings = SettingsFile::at(folder.join("file/settings.json"));
    let changed = runtime().block_on(settings.change(Values::default().with("a", 1)));
    assert!(matches!(changed, Err(Error::File(_))), "{changed:?}");
}

#[test]
fn each_system_has_its_own_places() {
    let on = |system, variables: &[(&str, &str)]| {
        Folders::on(system, "mikoshi", |name| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| OsString::from(value))
        })
    };
    let home = ("HOME", "/home/a");
    let usual = on(System::Xdg, &[home]).unwrap();
    assert_eq!(usual.settings, Path::new("/home/a/.config/mikoshi"));
    assert_eq!(usual.state, Path::new("/home/a/.local/state/mikoshi"));
    assert_eq!(usual.cache, Path::new("/home/a/.cache/mikoshi"));
    assert_eq!(usual.data, Path::new("/home/a/.local/share/mikoshi"));
    let chosen = on(
        System::Xdg,
        &[
            home,
            ("XDG_CONFIG_HOME", "/c"),
            ("XDG_CACHE_HOME", "no"),
            ("XDG_DATA_HOME", "/d"),
        ],
    );
    let chosen = chosen.unwrap();
    assert_eq!(chosen.data, Path::new("/d/mikoshi"));
    assert_eq!(chosen.settings, Path::new("/c/mikoshi"));
    assert_eq!(chosen.cache, usual.cache, "a relative path is passed over");
    let mac = on(System::Mac, &[home]).unwrap();
    assert_eq!(
        mac.settings,
        Path::new("/home/a/Library/Application Support/mikoshi")
    );
    assert_eq!(mac.cache, Path::new("/home/a/Library/Caches/mikoshi"));
    let windows = [
        ("APPDATA", r"C:\Users\a\AppData\Roaming"),
        ("LOCALAPPDATA", r"C:\Users\a\AppData\Local"),
    ];
    let windows = on(System::Windows, &windows).unwrap();
    assert!(windows.settings.to_string_lossy().contains("Roaming"));
    assert!(windows.cache.to_string_lossy().contains("Local"));
    assert!(windows.data.to_string_lossy().contains("Roaming"));
    assert_eq!(mac.data, mac.settings);
    for system in [System::Xdg, System::Mac, System::Windows] {
        assert_eq!(on(system, &[]), None);
        assert_eq!(on(system, &[("HOME", "a"), ("APPDATA", "b")]), None);
    }
    // What a path is depends on the system it is for, and not on the one that asks.
    for home in [r"C:\Users\a", r"\\server\a"] {
        for system in [System::Xdg, System::Mac] {
            assert_eq!(on(system, &[("HOME", home)]), None, "{home}");
        }
        let there = [("APPDATA", home), ("LOCALAPPDATA", home)];
        assert!(on(System::Windows, &there).is_some(), "{home}");
    }
    for home in ["/home/a", "C:a", "C:", r"a:\b:\", r"\a", ""] {
        let there = [("APPDATA", home), ("LOCALAPPDATA", home)];
        let is_drive = home == r"a:\b:\";
        assert_eq!(on(System::Windows, &there).is_some(), is_drive, "{home}");
    }
}
