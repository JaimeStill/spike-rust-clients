//! Fonts: each stack resolves as CSS resolves `font-family`, and says how.

use native_catalog::{Desktop, Fonts, MAX_FACES};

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
