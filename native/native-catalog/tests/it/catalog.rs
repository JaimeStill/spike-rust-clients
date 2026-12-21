//! The catalog's three sources: a person's set shadows the system's, which shadows the shipped;
//! a damaged file is listed with its notice; a folder's limits hold.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::path::PathBuf;

use native_catalog::{Catalog, MAX_FILES, Source};
use native_tokens::{Choice, DEFAULT_PALETTE, Families, MAX_BYTES, MAX_NOTICES, Problem, Scheme};

/// An empty folder of the test's own, under the build's target folder.
fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("catalog")
        .join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

const WARM: &str = "format = 1\nextends = \"github\"\n[dark]\nred = \"#ff4060\"\n";

#[test]
fn a_person_s_set_shadows_the_system_s_which_shadows_the_shipped() {
    let system = folder("shadow-system");
    let person = folder("shadow-person");
    fs::write(system.join("github.toml"), WARM).unwrap();
    fs::write(system.join("warm.toml"), WARM).unwrap();
    fs::write(person.join("warm.toml"), WARM).unwrap();
    fs::write(person.join("notes.txt"), "not a set").unwrap();
    let catalog = Catalog::read(&[(Source::System, system), (Source::Person, person)]).unwrap();
    let source = |name: &str| catalog.get(name).map(|l| l.source);
    assert_eq!(source("github"), Some(Source::System));
    assert_eq!(source("warm"), Some(Source::Person));
    assert_eq!(source("zen"), Some(Source::Shipped));
    assert_eq!(source("notes"), None);
    let names: Vec<&str> = catalog.list().iter().map(|l| l.name.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
}

#[test]
fn a_damaged_file_is_listed_with_its_notice_and_the_default_stands_in() {
    let person = folder("damaged");
    fs::write(person.join("broken.toml"), "format = 1\n[dark\n").unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let listed = catalog.get("broken").unwrap();
    assert!(
        matches!(listed.notices[0].problem, Problem::Unreadable { .. }),
        "{listed:?}"
    );
    assert_eq!(listed.notices[0].line, Some(2));
    assert!(!listed.families.palette);
    let choice = Choice {
        palette: "broken",
        ..Choice::default()
    };
    let resolved = catalog.resolve(&choice, Scheme::Dark);
    assert_eq!(
        resolved.palette,
        catalog.resolve(&Choice::default(), Scheme::Dark).palette
    );
    assert_eq!(resolved.notices, listed.notices);
}

#[test]
fn a_person_s_palette_that_fails_the_check_is_listed_with_its_warnings_and_used() {
    let person = folder("failing");
    // A dark red on a dark ground: its ink can still be worked out, but the stated solid's label
    // and band fail.
    let text = "format = 1\nextends = \"github\"\n[dark]\nred = \"#2a0005\"\nink = \"#303030\"\n";
    fs::write(person.join("murky.toml"), text).unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let listed = catalog.get("murky").unwrap();
    assert!(listed.families.palette);
    assert!(listed.findings > 0, "{listed:?}");
    assert_eq!(listed.notices, []);
}

#[test]
fn a_palette_s_warnings_are_those_it_adds_to_the_set_it_extends_as_a_linter_s_against_its_baseline()
{
    let person = folder("baseline");
    // Zen's own hues fail the backstop, and a set that only extends it adds nothing.
    fs::write(person.join("same.toml"), "format = 1\nextends = \"zen\"\n").unwrap();
    // Pale text on zen's ground: what fails for it is its own; zen's backstop stays zen's.
    let pale = "format = 1\nextends = \"zen\"\n[light]\nink = \"#9a9a9a\"\n";
    fs::write(person.join("pale.toml"), pale).unwrap();
    // The same pale text naming nothing to extend is laid over the default, zen's palette, its baseline.
    let alone = "format = 1\nroles = { primary = \"blue\" }\n[light]\nink = \"#9a9a9a\"\n";
    fs::write(person.join("alone.toml"), alone).unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let zen: usize = [Scheme::Light, Scheme::Dark]
        .map(|scheme| catalog.findings(DEFAULT_PALETTE, scheme).len())
        .iter()
        .sum();
    assert!(zen > 0, "zen fails its backstop");

    let same = catalog.warnings("same");
    assert_eq!(same.baseline, "zen");
    assert_eq!((same.added.len(), same.inherited.len()), (0, zen));
    assert_eq!(
        catalog.get("same").map(|it| (it.added, it.findings)),
        Some((0, zen))
    );

    let pale = catalog.warnings("pale");
    assert!(!pale.added.is_empty(), "{pale:?}");
    assert_eq!(pale.inherited.len(), zen, "zen's are kept, and only zen's");
    let ink = pale.added.iter().map(|(_, it)| it.token.to_string());
    assert!(
        ink.clone().all(|it| it == "ink"),
        "{:?}",
        ink.collect::<Vec<_>>()
    );
    assert!(
        pale.added
            .iter()
            .all(|(scheme, _)| *scheme == Scheme::Light)
    );

    let alone = catalog.warnings("alone");
    assert_eq!(alone.baseline, "default");
    assert_eq!(alone.missing, None, "the default it is laid over is there");
    assert_eq!(alone.inherited.len(), zen, "{alone:?}");
    assert_eq!(alone.added.len(), pale.added.len());
}

#[test]
fn a_warning_a_set_makes_worse_than_its_baseline_s_is_its_own() {
    let person = folder("worse");
    // Zen's light cyan ink sits 0.044 from its blue ink, a backstop warning; this puts it on blue's.
    let catalog = Catalog::read(&[]).unwrap();
    let blue = catalog.resolve(&Choice::default(), Scheme::Light).palette;
    let blue = blue.get(native_tokens::Token::Hue(
        native_tokens::Hue::Blue,
        native_tokens::Step::Ink,
    ));
    let worse = format!(
        "format = 1\nextends = \"zen\"\n[light]\ncyan = {{ ink = \"{}\" }}\n",
        blue
    );
    fs::write(person.join("worse.toml"), worse).unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let found = catalog.warnings("worse");
    let cyan_ink = |list: &[(Scheme, native_tokens::Finding)]| {
        list.iter()
            .filter(|(scheme, it)| *scheme == Scheme::Light && it.token.to_string() == "cyan.ink")
            .filter(|(_, it)| matches!(it.fault, native_tokens::Fault::Near { .. }))
            .count()
    };
    assert_eq!(cyan_ink(&found.added), 1, "{found:#?}");
    assert_eq!(cyan_ink(&found.inherited), 0, "{found:#?}");
}

#[test]
fn a_set_that_extends_a_missing_one_names_it_as_missing_and_not_as_its_baseline() {
    let person = folder("gone");
    fs::write(
        person.join("orphan.toml"),
        "format = 1\nextends = \"gone\"\n",
    )
    .unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let found = catalog.warnings("orphan");
    assert_eq!(found.baseline, "default");
    assert_eq!(found.missing.as_deref(), Some("gone"));
}

#[test]
fn a_folder_reads_at_most_its_limit_of_files_and_says_so() {
    let person = folder("many");
    for i in 0..=MAX_FILES {
        fs::write(person.join(format!("set{i:02}.toml")), WARM).unwrap();
    }
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let mine = catalog.list().iter().filter(|l| l.source == Source::Person);
    assert_eq!(mine.count(), MAX_FILES);
    assert!(catalog.get(&format!("set{MAX_FILES:02}")).is_none());
    let told = &catalog.notices()[0];
    assert!(matches!(
        told.problem,
        Problem::TooManyFiles { files, limit } if files == MAX_FILES + 1 && limit == MAX_FILES
    ));
    // The folder by its own name, never by the path that holds the person's home.
    assert_eq!(told.file, "the folder many");
}

#[test]
fn a_file_over_the_limit_is_refused_without_being_read_whole() {
    let person = folder("large");
    let mut text = String::from("format = 1\n");
    text.push_str(&"# padding\n".repeat(MAX_BYTES));
    fs::write(person.join("huge.toml"), &text).unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let listed = catalog.get("huge").unwrap();
    // Its true size, though only its length was read.
    assert!(matches!(
        listed.notices[0].problem,
        Problem::TooLarge { bytes } if bytes == text.len()
    ));
}

#[test]
fn a_folder_that_does_not_exist_holds_no_sets() {
    let none = folder("absent").join("nowhere");
    let catalog = Catalog::read(&[(Source::Person, none)]).unwrap();
    assert!(catalog.list().iter().all(|l| l.source == Source::Shipped));
    assert_eq!(catalog.notices(), []);
}

#[test]
fn what_is_no_regular_file_is_passed_over_and_said_so_without_being_opened() {
    let person = folder("not-files");
    fs::create_dir_all(person.join("folder.toml")).unwrap();
    // A pipe would hold a reader that opened it until something wrote to it.
    #[cfg(unix)]
    {
        let made = std::process::Command::new("mkfifo")
            .arg(person.join("pipe.toml"))
            .status()
            .unwrap();
        assert!(made.success());
    }
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let mut names = vec!["folder"];
    if cfg!(unix) {
        names.push("pipe");
    }
    for name in names {
        let listed = catalog.get(name).unwrap();
        assert_eq!(listed.notices[0].problem, Problem::NotAFile, "{name}");
        assert_eq!(listed.notices[0].file, format!("{name}.toml"));
    }
}

#[test]
fn a_person_s_default_is_passed_over_and_the_built_in_one_stands() {
    let person = folder("reserved");
    fs::write(
        person.join("default.toml"),
        "format = 1\n[light]\nbg = \"#ff0000\"\n",
    )
    .unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    assert_eq!(catalog.get("default").unwrap().source, Source::Shipped);
    assert_eq!(catalog.notices()[0].problem, Problem::Reserved);
    assert_eq!(catalog.notices()[0].file, "default.toml");
    let zen = Choice {
        palette: "zen",
        ..Choice::default()
    };
    let ground = catalog.resolve(&zen, Scheme::Light).palette;
    assert_ne!(
        ground.neutral(native_tokens::Neutral::Bg).channels(),
        [0xff, 0, 0]
    );
}

#[test]
fn sets_in_a_cycle_are_listed_with_the_notice_that_says_so() {
    let person = folder("cycle");
    fs::write(
        person.join("a.toml"),
        "format = 1\nextends = \"b\"\n[dark]\nred = \"#ff4060\"\n",
    )
    .unwrap();
    fs::write(person.join("b.toml"), "format = 1\nextends = \"a\"\n").unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    for name in ["a", "b"] {
        let listed = catalog.get(name).unwrap();
        assert_eq!(listed.families, Families::NONE, "{name}");
        assert!(
            listed.notices.iter().any(|n| n.problem == Problem::Cycle),
            "{name}: {listed:?}"
        );
    }
}

#[test]
fn a_file_with_many_faults_gives_its_first_few_by_line_and_counts_the_rest() {
    let person = folder("noisy");
    let mut text = String::from("format = 1\n[light]\n");
    for i in 0..500 {
        text.push_str(&format!("odd{i:03} = 1\n"));
    }
    fs::write(person.join("noisy.toml"), &text).unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let notices = &catalog.get("noisy").unwrap().notices;
    assert_eq!(notices.len(), MAX_NOTICES + 1);
    let lines: Vec<_> = notices[..MAX_NOTICES]
        .iter()
        .map(|n| n.line.unwrap())
        .collect();
    assert_eq!(lines, (3..3 + MAX_NOTICES).collect::<Vec<_>>());
    assert_eq!(
        notices[MAX_NOTICES].problem,
        Problem::More {
            count: 500 - MAX_NOTICES
        }
    );
}

#[test]
fn the_default_palette_is_the_one_it_is_named_by() {
    let catalog = Catalog::read(&[]).unwrap();
    let zen = Choice {
        palette: DEFAULT_PALETTE,
        ..Choice::default()
    };
    for scheme in [Scheme::Light, Scheme::Dark] {
        assert_eq!(
            catalog.resolve(&zen, scheme).palette,
            catalog.resolve(&Choice::default(), scheme).palette
        );
    }
}

#[cfg(unix)]
#[test]
fn a_file_that_can_t_be_opened_is_told_of_as_such() {
    use std::os::unix::fs::PermissionsExt;
    let person = folder("unopenable");
    let file = person.join("locked.toml");
    fs::write(&file, "format = 1\n").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&file).is_ok() {
        return; // Run with the right to read anything: nothing to see.
    }
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let listed = catalog.get("locked").unwrap();
    assert!(
        matches!(&listed.notices[0].problem, Problem::Unopenable { reason } if reason == "permission denied"),
        "{:?}",
        listed.notices
    );
}

#[test]
fn a_failure_is_the_same_by_its_token_its_rule_and_what_it_is_against_whatever_it_measures() {
    use native_tokens::{Fault, Finding, Neutral, Token};
    let on = |against, measured| Finding {
        token: Token::Neutral(Neutral::Muted),
        fault: Fault::Contrast {
            against: Token::Neutral(against),
            measured,
            needs: 4.5,
        },
    };
    assert!(on(Neutral::Bg, 3.0).is_same_as(&on(Neutral::Bg, 2.0)));
    assert!(!on(Neutral::Bg, 3.0).is_same_as(&on(Neutral::Raised, 3.0)));
    let apart = Finding {
        fault: Fault::Distance {
            against: Token::Neutral(Neutral::Bg),
            measured: 3.0,
            needs: 4.5,
        },
        ..on(Neutral::Bg, 3.0)
    };
    assert!(!on(Neutral::Bg, 3.0).is_same_as(&apart));
    let other = Finding {
        token: Token::Neutral(Neutral::Faint),
        ..on(Neutral::Bg, 3.0)
    };
    assert!(!on(Neutral::Bg, 3.0).is_same_as(&other), "another token's");
    // Kept only where it is no worse than the baseline's.
    assert!(on(Neutral::Bg, 3.0).is_kept_from(&on(Neutral::Bg, 3.0)));
    assert!(on(Neutral::Bg, 3.5).is_kept_from(&on(Neutral::Bg, 3.0)));
    assert!(!on(Neutral::Bg, 2.0).is_kept_from(&on(Neutral::Bg, 3.0)));
}
