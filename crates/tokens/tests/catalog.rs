//! The catalog's three sources: a person's set shadows the system's, which shadows the shipped;
//! a damaged file is listed with its notice; a folder's limits hold.
#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::fs;
use std::path::PathBuf;

use native_tokens::{Catalog, Choice, MAX_BYTES, MAX_FILES, Problem, Scheme, Source};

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
fn a_folder_reads_at_most_its_limit_of_files_and_says_so() {
    let person = folder("many");
    for i in 0..=MAX_FILES {
        fs::write(person.join(format!("set{i:02}.toml")), WARM).unwrap();
    }
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let mine = catalog.list().iter().filter(|l| l.source == Source::Person);
    assert_eq!(mine.count(), MAX_FILES);
    assert!(catalog.get(&format!("set{MAX_FILES:02}")).is_none());
    assert!(matches!(
        catalog.notices()[0].problem,
        Problem::TooManyFiles { files, limit } if files == MAX_FILES + 1 && limit == MAX_FILES
    ));
}

#[test]
fn a_file_over_the_limit_is_refused_without_being_read_whole() {
    let person = folder("large");
    let mut text = String::from("format = 1\n");
    text.push_str(&"# padding\n".repeat(MAX_BYTES));
    fs::write(person.join("huge.toml"), &text).unwrap();
    let catalog = Catalog::read(&[(Source::Person, person)]).unwrap();
    let listed = catalog.get("huge").unwrap();
    assert!(matches!(
        listed.notices[0].problem,
        Problem::TooLarge { bytes } if bytes == MAX_BYTES + 1
    ));
}

#[test]
fn a_folder_that_does_not_exist_holds_no_sets() {
    let none = folder("absent").join("nowhere");
    let catalog = Catalog::read(&[(Source::Person, none)]).unwrap();
    assert!(catalog.list().iter().all(|l| l.source == Source::Shipped));
    assert_eq!(catalog.notices(), []);
}
