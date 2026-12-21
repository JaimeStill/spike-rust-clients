//! Fonts: each stack resolves as CSS resolves `font-family`, and says how.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use native_catalog::{
    Desktop, Fonts, MAX_FACE_BYTES, MAX_FACES, MAX_FOLDER_BYTES, MAX_FOLDER_FILES, MAX_LOOKED_AT,
};

fn stack(names: &[&str]) -> Vec<String> {
    names.iter().map(|it| (*it).to_owned()).collect()
}

/// The default set's `font.ui`.
const MONO: &[&str] = &[
    "ui-monospace",
    "Cascadia Code",
    "Source Code Pro",
    "Menlo",
    "Consolas",
    "DejaVu Sans Mono",
    "monospace",
];

#[test]
fn a_stack_the_machine_lacks_falls_back_to_the_shipped_face_of_its_kind_and_says_so() {
    let mut fonts = Fonts::shipped();
    let mono = fonts.resolve(&stack(MONO));
    assert_eq!(mono.family, "JetBrains Mono", "{mono}");
    assert_eq!(mono.matched, None);
    assert_eq!(mono.missing, stack(MONO));
    assert!(mono.to_string().contains("shipped"), "{mono}");
    let sans = fonts.resolve(&stack(&["No Such Family", "sans-serif"]));
    assert_eq!(sans.family, "Inter", "{sans}");
}

#[test]
fn the_first_family_the_machine_has_is_drawn_and_those_before_it_are_named() {
    let mut fonts = Fonts::shipped();
    let found = fonts.resolve(&stack(&[
        "No Such Family",
        "Inter",
        "JetBrains Mono",
        "monospace",
    ]));
    assert_eq!(found.family, "Inter");
    assert_eq!(found.matched.as_deref(), Some("Inter"));
    assert_eq!(found.missing, stack(&["No Such Family"]));
    assert!(
        found.to_string().contains("not here: No Such Family"),
        "{found}"
    );
    assert!(!found.faces.is_empty() && found.faces.len() <= MAX_FACES);
    assert!(
        found
            .faces
            .iter()
            .all(|it| it.family == "Inter" && it.variable)
    );
}

#[test]
fn ui_monospace_is_the_desktop_s_monospace_face_where_it_names_one() {
    let desktop = Desktop {
        monospace: Some("JetBrains Mono".to_owned()),
    };
    let mut fonts = Fonts::read(&[], desktop);
    let ui = fonts.resolve(&stack(&["ui-monospace", "Inter"]));
    assert_eq!(ui.family, "JetBrains Mono", "{ui}");
    assert_eq!(ui.matched.as_deref(), Some("ui-monospace"));
    let mut none = Fonts::read(&[], Desktop::default());
    let ui = none.resolve(&stack(&["ui-monospace", "Inter"]));
    assert_eq!(
        ui.family, "Inter",
        "without a desktop's face it is passed over, as a browser does: {ui}"
    );
}

#[test]
fn a_feed_has_every_stack_once_and_the_generics() {
    let mut fonts = Fonts::shipped();
    let feed = fonts.feed([stack(MONO), stack(MONO), stack(&["Inter"])]);
    let stacks: Vec<_> = feed.stacks.iter().map(|it| it.stack.clone()).collect();
    assert_eq!(
        stacks,
        [
            stack(MONO),
            stack(&["Inter"]),
            stack(&["sans-serif"]),
            stack(&["monospace"])
        ]
    );
    assert_eq!(feed.fallback.len(), 2);
}

/// What this machine resolves the default set's stacks to, printed for the record: run with `--nocapture`.
#[test]
fn what_this_machine_draws_the_default_stacks_in() {
    let mut fonts = Fonts::read(&[], Desktop::default());
    for names in [MONO, &["system-ui", "sans-serif"][..]] {
        let found = fonts.resolve(&stack(names));
        println!("{found} {:?}", found.faces);
        assert!(!found.faces.is_empty(), "{found}");
    }
}

#[test]
fn a_desktop_font_name_is_read_without_its_size() {
    assert_eq!(native_catalog::family("Adwaita Mono 11"), "Adwaita Mono");
    assert_eq!(native_catalog::family("JetBrains Mono"), "JetBrains Mono");
    assert_eq!(
        native_catalog::family("Noto Sans Mono 10.5"),
        "Noto Sans Mono"
    );
}

/// What the desktop says here, printed for the record: run with `--nocapture`.
#[test]
fn what_this_desktop_says() {
    let desktop = native_catalog::desktop();
    let mut fonts = Fonts::read(&[], desktop.clone());
    println!("{desktop:?}: {}", fonts.resolve(&stack(MONO)));
}

#[test]
fn faces_resolved_on_their_own_thread_are_those_resolved_where_asked() {
    let stacks = vec![stack(MONO), stack(&["No Such Family", "sans-serif"])];
    let resolving = native_catalog::Resolving::start("test", Vec::new(), stacks.clone());
    let feed = resolving.feed();
    let here = Fonts::read(&[], native_catalog::desktop()).feed(stacks.clone());
    for asked in &stacks {
        let (there, here) = (feed.get(asked), here.get(asked));
        assert!(there.is_some(), "{asked:?} resolved");
        assert_eq!(there.map(|it| &it.family), here.map(|it| &it.family));
    }
}

/// An empty folder of the test's own, under the build's target folder.
fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fonts")
        .join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap_or_else(|it| panic!("{it}"));
    folder
}

/// The notes of reading a person's folder, which has to end within a few seconds.
fn notes_of(folder: PathBuf) -> Vec<String> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let fonts = Fonts::read(&[folder], Desktop::default());
        _ = tell.send(fonts.notes().to_vec());
    });
    told.recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|_| panic!("reading the folder never ended"))
}

#[cfg(unix)]
#[test]
fn a_pipe_named_as_a_font_is_passed_over_and_said_so_without_being_opened() {
    let folder = folder("pipe");
    let pipe = folder.join("pipe.ttf");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.is_ok_and(|it| it.success()), "mkfifo");
    let notes = notes_of(folder);
    assert!(
        notes
            .iter()
            .any(|it| it.contains("pipe.ttf") && it.contains("isn't a regular file")),
        "{notes:?}"
    );
}

#[test]
fn a_face_larger_than_the_limit_is_passed_over_unread_and_said_so() {
    let folder = folder("large");
    let file = fs::File::create(folder.join("large.ttf")).unwrap_or_else(|it| panic!("{it}"));
    // Sparse: it takes no room on the disk.
    file.set_len(MAX_FACE_BYTES as u64 + 1)
        .unwrap_or_else(|it| panic!("{it}"));
    fs::write(folder.join("small.ttf"), b"not a font").unwrap_or_else(|it| panic!("{it}"));
    let notes = notes_of(folder);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].contains("large.ttf") && notes[0].contains("larger than"),
        "{notes:?}"
    );
}

#[test]
fn a_folder_reads_at_most_its_limit_of_font_files_and_says_so() {
    let folder = folder("many");
    for number in 0..=MAX_FOLDER_FILES {
        fs::write(folder.join(format!("{number:04}.ttf")), b"not a font")
            .unwrap_or_else(|it| panic!("{it}"));
    }
    let notes = notes_of(folder);
    let said = format!(
        "only the first {MAX_FOLDER_FILES} of its {} font files",
        MAX_FOLDER_FILES + 1
    );
    assert!(notes.iter().any(|it| it.contains(&said)), "{notes:?}");
}

#[test]
fn a_folder_s_walk_stops_at_its_limit_of_entries_and_says_so() {
    let folder = folder("crowded");
    for number in 0..=MAX_LOOKED_AT {
        fs::write(folder.join(format!("{number:05}.txt")), b"").unwrap_or_else(|it| panic!("{it}"));
    }
    let notes = notes_of(folder);
    let said = format!("only the first {MAX_LOOKED_AT} entries");
    assert!(notes.iter().any(|it| it.contains(&said)), "{notes:?}");
}

#[test]
fn a_folder_s_fonts_are_read_to_at_most_its_limit_of_bytes_and_each_note_names_a_file_and_not_its_path()
 {
    let folder = folder("heavy");
    let each = MAX_FACE_BYTES - 1;
    let fit = MAX_FOLDER_BYTES / each;
    for number in 0..=fit {
        let file = fs::File::create(folder.join(format!("{number:02}.ttf")))
            .unwrap_or_else(|it| panic!("{it}"));
        // Sparse: it takes no room on the disk.
        file.set_len(each as u64)
            .unwrap_or_else(|it| panic!("{it}"));
    }
    // And one too large to be read at all, so that a note of each kind is looked at for a path.
    let large = fs::File::create(folder.join("large.ttf")).unwrap_or_else(|it| panic!("{it}"));
    large
        .set_len(MAX_FACE_BYTES as u64 + 1)
        .unwrap_or_else(|it| panic!("{it}"));
    let shown = folder.display().to_string();
    let notes = notes_of(folder);
    let last =
        format!("{fit:02}.ttf: passed over, since the folder's fonts would come to more than");
    assert!(notes.iter().any(|it| it.contains(&last)), "{notes:?}");
    assert!(notes.iter().any(|it| it.contains("large.ttf")), "{notes:?}");
    assert!(notes.iter().all(|it| !it.contains(&shown)), "{notes:?}");
}
