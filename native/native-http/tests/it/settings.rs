//! SettingsFile survive other windows, other versions, and damage.

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::Path;

use crate::support::saving::names;
use crate::support::{folder, runtime};
use native_core::error::Error;
use native_http::folders::{Folders, System, downloads_on};
use native_http::settings::{FORMAT_KEY, Format, SettingsFile, Values};

/// A format whose earlier files mean what they say.
const UNCHANGED: Format = Format {
    number: 1,
    migrate: |_, values| values,
};

#[test]
fn a_change_keeps_what_it_does_not_name() {
    let path = folder("settings-kept").join("deep/settings.json");
    let runtime = runtime();
    let settings = SettingsFile::at(&path, UNCHANGED);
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
                let (runtime, settings) = (runtime(), SettingsFile::at(path, UNCHANGED));
                for round in 0..10 {
                    let name = format!("window {window}");
                    let change = Values::default().with(&name, round).with("last", window);
                    runtime.block_on(settings.change(change)).unwrap();
                }
            });
        }
    });
    let values = SettingsFile::at(&path, UNCHANGED).read_now().unwrap();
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
        let settings = SettingsFile::at(&path, UNCHANGED);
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
    let settings = SettingsFile::at(folder.join("settings.json"), UNCHANGED);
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
    let settings = SettingsFile::at(folder.join("file/settings.json"), UNCHANGED);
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

/// Format 2, which notes the format it migrated from, and gives `overlap` a value.
const SECOND: Format = Format {
    number: 2,
    migrate: |from, values| values.with("from", from).with("overlap", "migrated"),
};

#[cfg(test)]
fn kept(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn the_file_owns_its_format_and_no_change_can_name_it() {
    let path = folder("settings-format-owned").join("settings.json");
    let settings = SettingsFile::at(&path, SECOND);
    let change = Values::default()
        .with(FORMAT_KEY, 99)
        .with("palette", "zen");
    let held = runtime().block_on(settings.change(change)).unwrap();
    assert_eq!(kept(&path)[FORMAT_KEY], 2, "{}", kept(&path));
    assert_eq!(held.get::<u32>(FORMAT_KEY), None, "it is no value");
    assert_eq!(held.get("palette"), Some("zen".to_owned()));
    // Nor is it read as one, or changed by a migration.
    let naming = Format {
        number: 3,
        migrate: |_, values| values.with(FORMAT_KEY, 0),
    };
    let read = SettingsFile::at(&path, naming).read_now().unwrap();
    assert_eq!(read.get::<u32>(FORMAT_KEY), None);
    let changed = runtime().block_on(SettingsFile::at(&path, naming).change(Values::default()));
    assert_eq!(changed.unwrap().get::<u32>(FORMAT_KEY), None);
    assert_eq!(kept(&path)[FORMAT_KEY], 3, "{}", kept(&path));
}

#[test]
fn a_change_writes_the_file_in_one_form_whatever_form_it_was_in() {
    let path = folder("settings-form").join("settings.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{\"zeta\":  1,\n\t\"alpha\" : [1,2]}").unwrap();
    let settings = SettingsFile::at(&path, UNCHANGED);
    runtime()
        .block_on(settings.change(Values::default().with("mid", "x")))
        .unwrap();
    let text = fs::read_to_string(&path).unwrap();
    let form = "{\n  \"alpha\": [\n    1,\n    2\n  ],\n  \"format\": 1,\n  \"mid\": \"x\",\n  \"zeta\": 1\n}\n";
    assert_eq!(text, form);
    runtime()
        .block_on(settings.change(Values::default().with("mid", "x")))
        .unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        form,
        "the same settings are the same bytes"
    );
}

#[test]
fn a_change_leaves_the_file_and_its_lock_and_nothing_else() {
    let folder = folder("settings-beside");
    let path = folder.join("settings.json");
    let settings = SettingsFile::at(&path, UNCHANGED);
    for value in 0..3 {
        runtime()
            .block_on(settings.change(Values::default().with("n", value)))
            .unwrap();
    }
    let mut left: Vec<OsString> = fs::read_dir(&folder)
        .unwrap()
        .map(|it| it.unwrap().file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["settings.json", "settings.lock"]);
}

#[cfg(unix)]
#[test]
fn a_change_keeps_who_may_read_the_file_and_a_new_one_is_its_users_alone() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let path = folder("settings-mode").join("settings.json");
    let settings = SettingsFile::at(&path, UNCHANGED);
    runtime()
        .block_on(settings.change(Values::default().with("n", 1)))
        .unwrap();
    assert_eq!(mode(&path), 0o600, "a new file");
    for chosen in [0o644, 0o640, 0o600] {
        fs::set_permissions(&path, fs::Permissions::from_mode(chosen)).unwrap();
        runtime()
            .block_on(settings.change(Values::default().with("n", 2)))
            .unwrap();
        assert_eq!(mode(&path), chosen, "{chosen:o}");
    }
}

#[test]
fn an_earlier_file_is_migrated_on_each_read_and_written_migrated_once_and_a_later_one_never() {
    // The rules, each seen to fail once:
    // 1. A file with no format, or an earlier one, is read migrated, from that format.
    // 2. Reading writes nothing.
    // 3. A change writes the file migrated, with this format, so it isn't migrated again.
    // 4. This format's file, or a later one's, isn't migrated, and a later format and its values are kept.
    // 5. A format that is there and can't be read isn't migrated, and is written back as it was.
    // 6. The file is migrated before the change is put beside it, so the change holds over what migrating gives.
    use serde_json::Value;
    let (none, json) = (Value::Null, |text: &str| {
        serde_json::from_str::<Value>(text).unwrap()
    });
    for (index, (file, from, format)) in [
        (None, Some(none.clone()), json("2")),
        (Some(r#"{"a":1,"later":"x"}"#), Some(none), json("2")),
        (
            Some(r#"{"format":0,"a":1,"later":"x"}"#),
            Some(0.into()),
            json("2"),
        ),
        (
            Some(r#"{"format":1,"a":1,"later":"x"}"#),
            Some(1.into()),
            json("2"),
        ),
        (Some(r#"{"format":2,"a":1,"later":"x"}"#), None, json("2")),
        (Some(r#"{"format":3,"a":1,"later":"x"}"#), None, json("3")),
        (
            Some(r#"{"format":"1","a":1,"later":"x"}"#),
            None,
            json(r#""1""#),
        ),
        (
            Some(r#"{"format":2.0,"a":1,"later":"x"}"#),
            None,
            json("2.0"),
        ),
        (
            Some(r#"{"format":4294967296,"a":1,"later":"x"}"#),
            None,
            json("4294967296"),
        ),
        (Some(r#"{"format":-1,"a":1,"later":"x"}"#), None, json("-1")),
    ]
    .into_iter()
    .enumerate()
    {
        let path = folder(&format!("settings-format-{index}")).join("settings.json");
        if let Some(file) = file {
            fs::write(&path, file).unwrap();
        }
        let settings = SettingsFile::at(&path, SECOND);
        let read = settings.read_now().unwrap();
        assert_eq!(read.get::<Value>("from"), from, "{index}");
        let before = fs::read(&path).ok();
        assert_eq!(
            before.as_deref(),
            file.map(str::as_bytes),
            "{index}: reading writes nothing"
        );

        let change = Values::default().with("b", 2).with("overlap", "changed");
        let held = runtime().block_on(settings.change(change)).unwrap();
        assert_eq!(held.get::<Value>("from"), from, "{index}");
        assert_eq!(held.get("overlap"), Some("changed".to_owned()), "{index}");
        let after = kept(&path);
        assert_eq!(after[FORMAT_KEY], format, "{index}: {after}");
        assert_eq!(after["b"], 2, "{index}: {after}");
        assert_eq!(after["overlap"], "changed", "{index}: {after}");
        assert_eq!(after.get("from"), from.as_ref(), "{index}: {after}");
        if file.is_some() {
            assert_eq!(
                (&after["a"], &after["later"]),
                (&1.into(), &"x".into()),
                "{index}: {after}"
            );
        }
        // Read again, it is in this format, or a later one, and isn't migrated again.
        let again = runtime().block_on(settings.change(Values::default().with("from", "mine")));
        assert_eq!(
            again.unwrap().get("from"),
            Some("mine".to_owned()),
            "{index}"
        );
        assert_eq!(
            settings.read_now().unwrap().get("from"),
            Some("mine".to_owned()),
            "{index}"
        );
    }
}

#[test]
fn downloads_go_where_a_browser_puts_them() {
    let on = |system, home: &'static str, dirs: Option<&'static str>| {
        downloads_on(
            system,
            |name| ["HOME", "USERPROFILE"].contains(&name).then(|| home.into()),
            |path| {
                assert!(path.ends_with(".config/user-dirs.dirs"), "{path:?}");
                dirs.map(str::as_bytes)
            },
        )
        .map(|it| it.to_string_lossy().replace('\\', "/"))
    };
    let dirs = |line| on(System::Xdg, "/home/a", Some(line));
    let is = |place: &str| Some(place.to_owned());
    let own = "# made by a tool\nXDG_DESKTOP_DIR=\"$HOME/Desk\"\nXDG_DOWNLOAD_DIR=\"$HOME/In\"\n";
    assert_eq!(dirs(own), is("/home/a/In"));
    assert_eq!(dirs("XDG_DOWNLOAD_DIR=\"/data/in\""), is("/data/in"));
    // The home itself stands for none there, and what isn't as the tool writes it is passed over.
    for none in [
        "",
        "XDG_DOWNLOAD_DIR=\"$HOME/\"",
        "XDG_DOWNLOAD_DIR=\"in\"",
        "XDG_DOWNLOAD_DIR=/data",
    ] {
        assert_eq!(dirs(none), is("/home/a/Downloads"), "{none}");
    }
    assert_eq!(on(System::Xdg, "/home/a", None), is("/home/a/Downloads"));
    assert_eq!(on(System::Mac, "/Users/a", None), is("/Users/a/Downloads"));
    assert_eq!(
        on(System::Windows, "C:/Users/a", None),
        is("C:/Users/a/Downloads")
    );
    assert_eq!(on(System::Xdg, "home", None), None);
}

/// It is read before there is a window, so a file with no end would be a program that never opens.
#[test]
fn a_file_of_the_folders_that_never_ends_is_passed_over() {
    let named = b"XDG_DOWNLOAD_DIR=\"/data/in\"\n";
    let endless = named.chain(std::io::repeat(b'#')).take(1 << 24);
    let read = std::cell::Cell::new(0);
    let opened = std::cell::Cell::new(Some(endless));
    let found = downloads_on(
        System::Xdg,
        |name| (name == "HOME").then(|| "/home/a".into()),
        |_| {
            let endless = opened.take()?;
            Some(Counted(endless, &read))
        },
    );
    assert_eq!(found, Some("/home/a/Downloads".into()));
    assert!(read.get() <= 1 << 20, "{} bytes", read.get());
}

/// What counts the bytes that are read of it.
struct Counted<'a, R>(R, &'a std::cell::Cell<usize>);

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let count = self.0.read(into)?;
        self.1.set(self.1.get() + count);
        Ok(count)
    }
}
