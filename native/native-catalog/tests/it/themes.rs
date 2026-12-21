//! The keeper of the resolved set: it resolves again only when what is wanted changes, and tells what is wrong once.

use std::fs;
use std::path::PathBuf;

use native_catalog::{Event, Source, Themes, Wanted};
use native_tokens::{Neutral, Scheme};

fn wanted(palette: &str, scheme: Scheme) -> Wanted {
    Wanted {
        palette: palette.to_owned(),
        space: "default".to_owned(),
        letters: "default".to_owned(),
        scheme,
        text: 15.0,
    }
}

#[test]
fn a_missing_set_is_told_of_once_and_the_default_stands_in() {
    let mut themes = Themes::read(Vec::new()).unwrap();
    themes.choose(&wanted("default", Scheme::Light));
    let usual = themes
        .resolved(&wanted("default", Scheme::Light))
        .into_owned();
    assert_eq!(themes.events(), [Event::Told(None)]);
    // The Query alone raises nothing, though the choice it is asked of wasn't chosen.
    let gone = themes.resolved(&wanted("gone", Scheme::Light)).into_owned();
    assert_eq!(themes.events(), []);
    themes.choose(&wanted("gone", Scheme::Light));
    let theme = themes.resolved(&wanted("gone", Scheme::Light)).into_owned();
    assert_eq!(theme, gone);
    // What a theme is made of; the default stood in, and only its notices say so.
    let looks = |it: &native_tokens::Resolved| (it.palette.clone(), it.space, it.letters.clone());
    assert_eq!(looks(&theme), looks(&usual));
    let events = themes.events();
    let [Event::Told(Some(told))] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert!(told.starts_with("gone: no such set"), "{told}");
    // A Query: asked again, it answers the same and raises nothing; choosing the same
    // again raises nothing either.
    assert_eq!(
        themes.resolved(&wanted("gone", Scheme::Light)).into_owned(),
        theme
    );
    let _ = themes.resolved(&wanted("gone", Scheme::Light));
    themes.choose(&wanted("gone", Scheme::Light));
    assert_eq!(themes.events(), []);
    // Read again, the same sets are as wrong as before: nothing new to tell, so a dismissal holds.
    themes.read_again();
    assert_eq!(
        themes.resolved(&wanted("gone", Scheme::Light)).into_owned(),
        theme
    );
    assert_eq!(themes.events(), []);
    themes.choose(&wanted("default", Scheme::Light));
    assert_eq!(themes.events(), [Event::Told(None)]);
}

#[test]
fn a_file_added_to_the_folder_shows_once_it_is_read_again() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("themes-added");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let mut themes = Themes::read(vec![(Source::Person, folder.clone())]).unwrap();
    themes.choose(&wanted("mine", Scheme::Dark));
    let before = themes.resolved(&wanted("mine", Scheme::Dark)).into_owned();
    let events = themes.events();
    assert!(
        matches!(events.as_slice(), [Event::Told(Some(_))]),
        "{events:?}"
    );
    fs::write(
        folder.join("mine.toml"),
        "format = 1\nextends = \"github\"\n[dark]\nbg = \"#000000\"\n",
    )
    .unwrap();
    assert!(themes.catalog().get("mine").is_none());
    // The read raises the Event, before anything asks for the theme.
    themes.read_again();
    // Github's dark scheme fails the check in three places, which mine keeps and doesn't add to: nothing to tell.
    assert_eq!(
        themes.events(),
        [Event::Told(None)],
        "read again with other notices"
    );
    let listed = themes.catalog().get("mine").unwrap();
    assert_eq!(listed.source, Source::Person);
    let after = themes.resolved(&wanted("mine", Scheme::Dark)).into_owned();
    assert_ne!(after.palette, before.palette);
    assert_eq!(after.palette.neutral(Neutral::Bg).channels(), [0, 0, 0]);
}
