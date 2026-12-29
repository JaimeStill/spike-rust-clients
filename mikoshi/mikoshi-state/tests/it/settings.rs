//! What a person chose holds at once, and the next time.

use std::fs;

use crate::support::Frame;
use crate::support::files::Place;
use crate::support::finished;
use crate::support::states::run;
use crate::support::{PSYOPS, World, context, silence};
use mikoshi_domain::error::Error;
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::store::Store;
use mikoshi_state::command::{Command, NoticeKey, Refusal};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::kit::controls::{Key, Kind, Press, route};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Request, Wait};
use mikoshi_state::settings::{
    self, CodeLines, Layout, Offered, Scheme, SetName, Setting, Settings, TextSize,
};
use mikoshi_state::state::{Event, State};

fn set(choice: Setting) -> Command {
    Command::Settings(settings::Command::Set(choice))
}

fn writes(state: &State) -> Vec<(Vec<Setting>, Wait)> {
    let waits = state.waits_for().into_iter();
    let writes = waits.filter_map(|wait| match &wait.request {
        Request::Settings(settings::Request::Write(choices)) => {
            Some((choices.clone(), wait.clone()))
        }
        _ => None,
    });
    writes.collect()
}

fn written(state: &mut State, kept: Result<Option<Settings>, Error>) {
    let (_, wait) = writes(state).remove(0);
    state.answer(&wait, Answer::Settings(kept));
}

const DARK: Setting = Setting::Scheme(Scheme::Dark);
const LIGHT: Setting = Setting::Scheme(Scheme::Light);
fn forest() -> Setting {
    Setting::Palette(SetName::new("everforest"))
}

fn name(name: &str) -> SetName {
    SetName::new(name)
}

#[test]
fn a_choice_holds_at_once_and_only_one_write_is_under_way() {
    let mut state = World::new().open("/");
    run(&mut state, [Command::ShowSettings]);
    assert_eq!(
        state.first_control(),
        Some(Focus::Dialog(InDialog::Palette))
    );
    run(&mut state, [DARK, forest(), LIGHT].map(set));
    assert_eq!(state.settings().scheme, Scheme::Light);
    let first = writes(&state);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, [DARK]);
    // Another window chose sans meanwhile, and its light scheme is older than what was chosen here.
    let there = Settings::default()
        .with(DARK)
        .with(Setting::Letters(name("sans")))
        .with(Setting::Contexts(false));
    written(&mut state, Ok(Some(there)));
    let here = state.settings();
    assert_eq!(
        (here.scheme, &here.palette),
        (Scheme::Light, &name("everforest"))
    );
    assert_eq!(here.letters, name("sans"));
    assert!(here.shows_contexts, "the other's side pane is its own");
    assert_eq!(writes(&state)[0].0, [forest(), LIGHT]);
    written(&mut state, Ok(None));
    assert_eq!(writes(&state), []);
}

#[test]
fn a_write_that_fails_is_told_and_goes_with_the_next_choice() {
    let mut state = World::new().open("/");
    run(&mut state, [DARK, forest()].map(set));
    written(&mut state, Err(silence()));
    assert_eq!(writes(&state)[0].0, [DARK, forest()]);
    written(&mut state, Err(silence()));
    assert_eq!(writes(&state), [], "it isn't tried for ever");
    assert_eq!(state.settings().scheme, Scheme::Dark);
    assert_eq!(state.settings_trouble(), Some(&silence()));
    assert_eq!(state.told().len(), 2);
    run(
        &mut state,
        [Command::Settings(settings::Command::Set(LIGHT))],
    );
    assert_eq!(writes(&state)[0].0, [forest(), LIGHT]);
    written(&mut state, Ok(None));
    assert_eq!(state.settings_trouble(), None);
}

/// What it does is seen by choosing it. A set of tokens has the name that its file has, which may be a person's own.
#[test]
fn each_option_is_one_word_in_small_letters() {
    let schemes = Scheme::ALL.iter().map(|it| it.label());
    let sizes = TextSize::ALL.iter().map(|it| it.label());
    let lines = CodeLines::ALL.iter().map(|it| it.label());
    let layouts = Layout::ALL.iter().map(|it| it.label());
    for label in schemes.chain(sizes).chain(lines).chain(layouts) {
        assert!(label.chars().all(|it| it.is_ascii_lowercase()), "{label}");
    }
}

#[test]
fn every_choice_is_kept_for_the_next_client() {
    let place = Place::new("chosen", Store::new(4, |it| it));
    let mut app = place.open("/");
    finished(&mut app, SOON);
    let choices = [
        forest(),
        DARK,
        Setting::Space(name("compact")),
        Setting::Letters(name("sans")),
        Setting::CodeLines(CodeLines::Scroll),
        Setting::Layout(Layout::Places),
        Setting::Shortcuts(false),
        Setting::TextSize(TextSize::Larger),
    ];
    for choice in choices.clone() {
        assert_eq!(
            app.run(Command::Settings(settings::Command::Set(choice))),
            Ok(())
        );
    }
    assert_eq!(app.run(Command::ToggleContexts), Ok(()));
    finished(&mut app, SOON);
    let chosen = app.state().settings().clone();
    assert!(!chosen.shows_contexts && !app.state().shows_contexts());
    let all = choices
        .iter()
        .fold(Settings::default(), |all, it| all.with(it.clone()));
    assert_eq!(chosen, all.with(Setting::Contexts(false)));
    assert_eq!(place.open("/").state().settings(), &chosen);

    // Two that run at once keep each other's.
    let (mut one, mut two) = (place.open("/"), place.open("/"));
    assert_eq!(
        one.run(Command::Settings(settings::Command::Set(LIGHT))),
        Ok(())
    );
    let zen = Setting::Palette(name("zen"));
    assert_eq!(
        two.run(Command::Settings(settings::Command::Set(zen))),
        Ok(())
    );
    finished(&mut one, SOON);
    finished(&mut two, SOON);
    let last = place.open("/");
    let last = last.state().settings();
    assert_eq!((last.scheme, &last.palette), (Scheme::Light, &name("zen")));
}

#[test]
fn settings_that_are_damaged_or_newer_cost_only_what_cannot_be_read() {
    let place = Place::new("odd-settings", Store::new(4, |it| it));
    let file = place.folders().settings.join("settings.json");
    fs::create_dir_all(place.folders().settings).unwrap();
    let odd = r#"{"palette":"neon","scheme":"dark","text_size":"huge","layout":"one","newer":[1]}"#;
    fs::write(&file, odd).unwrap();
    let (_, left) = Disk::open(&place.folders(), place.service.client());
    // A palette is any name, kept whether or not its set is there; a text size isn't, nor a layout. The first build with two
    // of those kept the usual one by this word.
    let neon = Setting::Palette(name("neon"));
    assert_eq!(left.settings, Settings::default().with(DARK).with(neon));
    assert_eq!(left.news, [""; 0]);
    let mut app = place.open("/");
    assert_eq!(
        app.run(Command::Settings(settings::Command::Set(LIGHT))),
        Ok(())
    );
    finished(&mut app, SOON);
    let kept: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(kept["newer"][0], 1);
    assert_eq!(
        kept["text_size"], "huge",
        "a choice this version can't read stays"
    );
    assert_eq!(kept["palette"], "neon");

    fs::write(&file, r#"{"palette":"#).unwrap();
    let mut app = place.open("/");
    assert_eq!(app.state().settings(), &Settings::default());
    assert_eq!(app.told().len(), 1);
}

#[test]
fn shortcuts_that_are_off_are_not_heard() {
    let mut state = World::new().open("/");
    let hears = |state: &State, key| {
        let place = state.place(&Focus::View(InView::Top));
        route(&Press::from(key), &place, &state.shortcuts())
    };
    assert_eq!(
        hears(&state, Key::Char('s')),
        Some(Ok(Command::ShowSettings))
    );
    run(&mut state, [Command::ShowSettings]);
    let switch = state.control(&Focus::Dialog(InDialog::Shortcuts)).unwrap();
    let Kind::Check {
        checked: true,
        toggle,
    } = switch.kind
    else {
        panic!("{switch:?}");
    };
    run(&mut state, [toggle.unwrap(), Command::Close]);
    assert_eq!(state.dialog(), None);
    assert_eq!(hears(&state, Key::Char('s')), None);
    assert_eq!(state.check(&Command::ShowSettings), Ok::<_, Refusal>(()));
}

/// The sets the shipped catalog offers, and `more` besides, each under its own name.
fn offered(more: &[&str]) -> Offered {
    let each = |names: &[&str]| {
        let names = names.iter().chain(more);
        names.map(|it| (name(it), (*it).to_owned())).collect()
    };
    Offered {
        palettes: each(&["catppuccin", "everforest", "github", "zen"]),
        spaces: each(&["compact", "default"]),
        letters: each(&["default", "sans"]),
        warned: Vec::new(),
    }
}

#[test]
fn the_words_an_earlier_version_kept_for_the_default_sets_are_chosen_anew_once_under_their_own_keys()
 {
    let place = Place::new("earlier-words", Store::new(4, |it| it));
    let file = place.folders().settings.join("settings.json");
    fs::create_dir_all(place.folders().settings).unwrap();
    // A palette a person named mono stays chosen: only space and type had these words.
    let earlier = r#"{"palette":"mono","space":"regular","letters":"mono"}"#;
    fs::write(&file, earlier).unwrap();
    let mut app = place.open("/");
    finished(&mut app, SOON);
    let read = place.open("/").state().settings().clone();
    assert_eq!(
        (&read.palette, &read.space, &read.letters),
        (
            &name("mono"),
            &SetName::default_set(),
            &SetName::default_set()
        ),
    );
    assert_eq!(read.text_size, TextSize::Regular);
    // Once, since the next change writes them in this format with it.
    let mut app = place.open("/");
    let large = Setting::TextSize(TextSize::Large);
    assert_eq!(
        app.run(Command::Settings(settings::Command::Set(large))),
        Ok(())
    );
    finished(&mut app, SOON);
    let kept: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(kept["format"], Settings::FORMAT, "{kept}");
    let words = (&kept["palette"], &kept["space"], &kept["letters"]);
    assert_eq!(
        words,
        (&"mono".into(), &"default".into(), &"default".into()),
        "{kept}"
    );
}

#[test]
fn the_palette_default_is_read_as_zen_whatever_the_format() {
    // An earlier version offered the default's palette apart from zen, though they are one.
    for earlier in [
        r#"{"palette":"default"}"#,
        r#"{"format":1,"palette":"default","letters":"mono"}"#,
        r#"{"format":"1","palette":"default"}"#,
        r#"{"format":3,"palette":"default"}"#,
    ] {
        let place = Place::new("default-palette", Store::new(4, |it| it));
        let file = place.folders().settings.join("settings.json");
        fs::create_dir_all(place.folders().settings).unwrap();
        fs::write(&file, earlier).unwrap();
        let read = place.open("/").state().settings().clone();
        assert_eq!(read.palette, name("zen"), "{earlier}");
    }
}

#[test]
fn a_later_version_s_file_keeps_its_format_and_what_it_holds_when_a_choice_is_saved() {
    let place = Place::new("later-format", Store::new(4, |it| it));
    let file = place.folders().settings.join("settings.json");
    fs::create_dir_all(place.folders().settings).unwrap();
    fs::write(&file, r#"{"format":3,"palette":"github","later":"x"}"#).unwrap();
    let mut app = place.open("/");
    assert_eq!(
        app.run(Command::Settings(settings::Command::Set(
            Setting::TextSize(TextSize::Large)
        ))),
        Ok(())
    );
    finished(&mut app, SOON);
    let kept: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(kept["format"], 3, "{kept}");
    assert_eq!(kept["later"], "x", "{kept}");
    assert_eq!(kept["text_size"], "large", "{kept}");
}

#[test]
fn a_person_s_space_set_named_regular_is_kept_when_missing_once_settings_are_migrated() {
    let place = Place::new("regular-kept", Store::new(4, |it| it));
    let mut app = place.open("/");
    app.offer_sets(offered(&[]));
    assert_eq!(
        app.run(Command::Settings(settings::Command::Set(Setting::Space(
            name("regular")
        )))),
        Ok(())
    );
    finished(&mut app, SOON);
    // At the next start, the person's regular.toml is damaged or away.
    let mut again = place.open("/");
    again.offer_sets(offered(&[]));
    finished(&mut again, SOON);
    assert_eq!(place.open("/").state().settings().space, name("regular"));
}

/// The options of one of the settings dialog's choices, as a person reads them, and which is chosen.
fn options(state: &State, control: InDialog) -> (Vec<String>, Option<usize>) {
    let at = Focus::Dialog(control);
    let Some(control) = state.control(&at) else {
        panic!("{at:?} isn't there");
    };
    let Kind::Choice {
        chosen, options, ..
    } = control.kind
    else {
        panic!("{control:?} is no choice");
    };
    (
        options.into_iter().map(|(label, _)| label).collect(),
        chosen,
    )
}

/// The rows of the settings, in order.
const ROWS: [InDialog; 7] = [
    InDialog::Palette,
    InDialog::Scheme,
    InDialog::Space,
    InDialog::Letters,
    InDialog::CodeLines,
    InDialog::Layout,
    InDialog::TextSize,
];

#[test]
fn the_keys_of_a_settings_row_choose_round_and_go_to_its_neighbours_and_stop_at_the_ends() {
    let mut state = World::new().open("/");
    run(&mut state, [Command::ShowSettings]);
    state.offer_sets(offered(&[]));
    let press = |state: &State, row, key| {
        let place = state.place(&Focus::Dialog(row));
        route(&Press::from(key), &place, &state.shortcuts()).and_then(Result::ok)
    };
    let stops = state.stops();
    let of = |row: &InDialog| {
        let row = Focus::Dialog(row.clone());
        stops.iter().position(|it| *it == row)
    };
    assert!(ROWS.is_sorted_by_key(of), "{stops:?}");
    // Each choice in the dialog is a row, and nothing else is.
    for stop in &stops {
        let Focus::Dialog(control) = stop else {
            continue;
        };
        let is_choice = matches!(state.place(stop).kind, Kind::Choice { .. });
        assert_eq!(control.is_setting(), is_choice, "{stop:?}");
    }
    for (at, row) in ROWS.iter().enumerate() {
        let before = Some(Command::GoToSetting(ROWS[at.saturating_sub(1)].clone()));
        let after = Some(Command::GoToSetting(
            ROWS[(at + 1).min(ROWS.len() - 1)].clone(),
        ));
        assert_eq!(press(&state, row.clone(), Key::Up), before, "{row:?}");
        assert_eq!(press(&state, row.clone(), Key::Down), after, "{row:?}");
        // The arrows choose, all the way round, from each option.
        let count = options(&state, row.clone()).0.len();
        assert!(count > 0, "{row:?}");
        for _ in 0..count {
            let [left, right] = [Key::Left, Key::Right].map(|key| press(&state, row.clone(), key));
            assert!(left.is_some() && right.is_some(), "{row:?}");
            run(&mut state, right);
        }
    }
    // Going there asks for the focus there, and nowhere but in the open settings.
    let _ = state.events();
    run(&mut state, [Command::GoToSetting(InDialog::Space)]);
    let asked = state.events();
    assert_eq!(
        asked,
        [Event::FocusRequested(Focus::Dialog(InDialog::Space))]
    );
    let name = Command::GoToSetting(InDialog::Name);
    assert_eq!(state.check(&name), Err(Refusal::NotThere));
    run(&mut state, [Command::Close, Command::ShowHelp]);
    let row = Command::GoToSetting(InDialog::Space);
    assert_eq!(state.check(&row), Err(Refusal::Covered));
}

#[test]
fn the_sets_offered_are_those_the_client_read_and_a_missing_choice_shows_as_missing() {
    let mut state = World::new().open("/");
    run(&mut state, [Command::ShowSettings]);
    let (none, _) = options(&state, InDialog::Palette);
    assert_eq!(
        none,
        ["zen (missing)"],
        "none are offered until the client reads its catalog"
    );
    state.offer_sets(offered(&[]));
    let (shipped, chosen) = options(&state, InDialog::Palette);
    assert_eq!(shipped, ["catppuccin", "everforest", "github", "zen"]);
    assert_eq!(chosen, Some(3), "zen is the default palette");
    let mine = "a-palette-with-a-name-far-longer-than-any-dialog-is-wide-and-then-some";
    let mut mine_too = offered(&[]);
    mine_too
        .palettes
        .push((name(mine), format!("{mine} (yours)")));
    state.offer_sets(mine_too);
    run(
        &mut state,
        [Command::Settings(settings::Command::Set(Setting::Palette(
            name(mine),
        )))],
    );
    let (labels, chosen) = options(&state, InDialog::Palette);
    assert_eq!(labels.len(), 5);
    assert_eq!(labels[chosen.unwrap()], format!("{mine} (yours)"));
    // Its file is gone: the name is kept, and shows as missing until the file returns.
    state.offer_sets(offered(&[]));
    let (labels, chosen) = options(&state, InDialog::Palette);
    assert_eq!(labels[chosen.unwrap()], format!("{mine} (missing)"));
    assert_eq!(state.settings().palette, name(mine));
    let (sizes, chosen) = options(&state, InDialog::TextSize);
    assert_eq!(sizes, ["small", "regular", "large", "larger", "largest"]);
    assert_eq!(chosen, Some(1));
}

#[test]
fn what_is_wrong_with_the_look_is_one_notice_told_once_for_each_text() {
    let mut state = World::new().open("/");
    let _ = state.told();
    let told = "neon: no such set; the default set stands in".to_owned();
    state.tell_of_look(Some(told.clone()));
    state.tell_of_look(Some(told.clone()));
    let look = |state: &State| {
        let notices = state.notices().iter();
        notices
            .filter(|(key, _)| **key == NoticeKey::Look)
            .map(|(_, notice)| notice.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(look(&state), std::slice::from_ref(&told));
    assert_eq!(state.told(), std::slice::from_ref(&told));
    // Dismissed, it stays so when the same is told again, as when the settings open.
    run(&mut state, [Command::Dismiss(NoticeKey::Look)]);
    state.tell_of_look(Some(told.clone()));
    assert_eq!(look(&state), [""; 0]);
    assert_eq!(state.told(), [""; 0]);
    // Something else wrong is told.
    let other = "neon.toml: not a file; passed over".to_owned();
    state.tell_of_look(Some(other.clone()));
    assert_eq!(look(&state), std::slice::from_ref(&other));
    assert_eq!(state.told(), std::slice::from_ref(&other));
    // A text that replaces one still shown is told, and the same again is not.
    let third = "pale adds 36 warnings, listed in Settings.".to_owned();
    state.tell_of_look(Some(third.clone()));
    assert_eq!(look(&state), std::slice::from_ref(&third));
    assert_eq!(state.told(), std::slice::from_ref(&third));
    state.tell_of_look(Some(third.clone()));
    assert_eq!(state.told(), [""; 0]);
    state.tell_of_look(None);
    assert_eq!(look(&state), [""; 0]);
}

#[test]
fn a_choice_saved_before_any_sets_are_offered_is_kept_in_this_format() {
    // A person's first start, with no settings file: a set of their own named regular is chosen
    // and saved before the client offers any sets.
    let place = Place::new("format-kept", Store::new(4, |it| it));
    let file = place.folders().settings.join("settings.json");
    let mut app = place.open("/");
    let regular = Setting::Space(name("regular"));
    assert_eq!(
        app.run(Command::Settings(settings::Command::Set(regular))),
        Ok(())
    );
    finished(&mut app, SOON);
    let kept: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(kept["format"], Settings::FORMAT, "{kept}");
    // So a later start doesn't take it for an earlier version's word.
    assert_eq!(place.open("/").state().settings().space, name("regular"));
}

#[test]
fn the_settings_module_writes_one_choice_at_a_time_and_tells_what_it_could_not_keep() {
    let mut model = settings::Model::new(Settings::default());
    assert!(model.check(&settings::Command::Set(DARK)).is_ok());
    assert_eq!(model.effects(), None);
    model.apply(settings::Command::Set(DARK));
    assert_eq!(model.settings().scheme, Scheme::Dark, "it holds at once");
    let first = model.effects().unwrap();
    assert_eq!(first.request, settings::Request::Write(vec![DARK]));
    model.apply(settings::Command::Set(forest()));
    assert_eq!(model.effects(), Some(first.clone()), "one write at a time");
    model.answer(&first, Err(silence()));
    assert!(matches!(&model.events()[..], [settings::Event::NotKept(_)]));
    let second = model.effects().unwrap();
    assert_eq!(
        second.request,
        settings::Request::Write(vec![DARK, forest()])
    );
    assert_ne!(second.turn, first.turn, "a new write is another wait");
    let theirs = Settings::default().with(LIGHT);
    model.answer(&first, Ok(Some(theirs)));
    assert_eq!(
        model.effects(),
        Some(second.clone()),
        "a late answer ends nothing"
    );
    assert_eq!(model.settings().scheme, Scheme::Dark, "and changes nothing");
    assert_eq!(model.events(), []);
    model.answer(&second, Ok(None));
    assert_eq!((model.effects(), model.trouble()), (None, None));
    assert!(!model.is_keeping());
    model.answer(&second, Ok(None));
    assert_eq!(model.events(), [], "an answer to no write changes nothing");
}

#[test]
fn the_look_is_told_once_for_each_text_by_the_settings_module() {
    let mut model = settings::Model::new(Settings::default());
    let tell = |model: &mut settings::Model, told: Option<&str>| {
        model.apply(settings::Command::TellOfLook(told.map(str::to_owned)));
        model.events()
    };
    let wrong = |text: &str| settings::Event::LookWrong(text.to_owned());
    assert_eq!(tell(&mut model, Some("a")), [wrong("a")]);
    assert_eq!(tell(&mut model, Some("a")), []);
    assert_eq!(tell(&mut model, Some("b")), [wrong("b")]);
    assert_eq!(tell(&mut model, None), [settings::Event::LookRight]);
    assert_eq!(tell(&mut model, Some("b")), [wrong("b")]);
    let offered = offered(&["mine"]);
    model.apply(settings::Command::Offer(offered.clone()));
    assert_eq!(model.events(), []);
    assert_eq!(model.offered(), &offered);
}

#[test]
fn a_place_an_earlier_version_kept_among_the_settings_is_no_choice_and_goes_with_the_next_change() {
    let search = format!("/contexts/{}/search?q=clandestine", context(PSYOPS));
    for (index, format) in [r#""format":1,"#, ""].into_iter().enumerate() {
        let place = Place::new(&format!("earlier-place-{index}"), Store::new(4, |it| it));
        let file = place.folders().settings.join("settings.json");
        fs::create_dir_all(place.folders().settings).unwrap();
        let earlier = format!(r#"{{{format}"palette":"github","place":"{search}","later":1}}"#);
        fs::write(&file, earlier).unwrap();
        let (_, left) = Disk::open(&place.folders(), place.service.client());
        assert_eq!(left.place, Location::HOME, "it isn't carried over");
        let mut app = place.open("/");
        assert_eq!(app.run(set(DARK)), Ok(()));
        finished(&mut app, SOON);
        let kept: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(kept.get("place"), None, "{kept}");
        assert_eq!(
            (&kept["palette"], &kept["later"]),
            (&"github".into(), &1.into())
        );
    }
}
