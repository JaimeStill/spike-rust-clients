//! What a person chose holds at once, and the next time.

#[cfg(test)]
mod support;

use std::fs;

use mikoshi_domain::error::Error;
use mikoshi_fixture::server::SOON;
use mikoshi_fixture::store::Store;
use mikoshi_state::command::{Command, Refusal};
use mikoshi_state::disk::Disk;
use mikoshi_state::focus::{Focus, InDialog, InHeader, InView};
use mikoshi_state::kit::router::{Key, Press, Role, route};
use mikoshi_state::request::{Answer, Request, Wait};
use mikoshi_state::settings::{CodeLines, Letters, Palette, Scheme, Setting, Settings, Space};
use mikoshi_state::state::State;
use support::files::Place;
use support::states::run;
use support::{World, silence};

fn writes(state: &State) -> Vec<(Vec<Setting>, Wait)> {
    let waits = state.waits_for().into_iter();
    let writes = waits.filter_map(|wait| match &wait.request {
        Request::Settings(choices) => Some((choices.clone(), wait.clone())),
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
const FOREST: Setting = Setting::Palette(Palette::Everforest);

#[test]
fn a_choice_holds_at_once_and_only_one_write_is_under_way() {
    let mut state = World::new().open("/");
    run(&mut state, [Command::ShowSettings]);
    assert_eq!(state.focus(), &Focus::Dialog(InDialog::Palette));
    run(&mut state, [DARK, FOREST, LIGHT].map(Command::Set));
    assert_eq!(state.settings().scheme, Scheme::Light);
    let first = writes(&state);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, [DARK]);
    // Another window chose sans meanwhile, and its light scheme is older than what was chosen here.
    let there = Settings::default()
        .with(DARK)
        .with(Setting::Letters(Letters::Sans))
        .with(Setting::Contexts(false));
    written(&mut state, Ok(Some(there)));
    let here = state.settings();
    assert_eq!(
        (here.scheme, here.palette),
        (Scheme::Light, Palette::Everforest)
    );
    assert_eq!(here.letters, Letters::Sans);
    assert!(here.shows_contexts, "the other's side pane is its own");
    assert_eq!(writes(&state)[0].0, [FOREST, LIGHT]);
    written(&mut state, Ok(None));
    assert_eq!(writes(&state), []);
}

#[test]
fn a_write_that_fails_is_told_and_goes_with_the_next_choice() {
    let mut state = World::new().open("/");
    run(&mut state, [DARK, FOREST].map(Command::Set));
    written(&mut state, Err(silence()));
    assert_eq!(writes(&state)[0].0, [DARK, FOREST]);
    written(&mut state, Err(silence()));
    assert_eq!(writes(&state), [], "it isn't tried for ever");
    assert_eq!(state.settings().scheme, Scheme::Dark);
    assert_eq!(state.settings_trouble(), Some(&silence()));
    assert_eq!(state.take_news().len(), 2);
    run(&mut state, [Command::Set(LIGHT)]);
    assert_eq!(writes(&state)[0].0, [FOREST, LIGHT]);
    written(&mut state, Ok(None));
    assert_eq!(state.settings_trouble(), None);
}

#[test]
fn every_choice_is_kept_for_the_next_client() {
    let place = Place::new("chosen", Store::new(4, |it| it));
    let mut app = place.open("/");
    app.finish(SOON);
    let choices = [
        FOREST,
        DARK,
        Setting::Space(Space::Compact),
        Setting::Letters(Letters::Sans),
        Setting::CodeLines(CodeLines::Scroll),
        Setting::Shortcuts(false),
    ];
    for choice in choices {
        assert_eq!(app.run(Command::Set(choice)), Ok(()));
    }
    assert_eq!(app.run(Command::ToggleContexts), Ok(()));
    app.finish(SOON);
    let chosen = *app.state().settings();
    assert!(!chosen.shows_contexts && !app.state().shows_contexts());
    let all = choices
        .iter()
        .fold(Settings::default(), |all, it| all.with(*it));
    assert_eq!(chosen, all.with(Setting::Contexts(false)));
    assert_eq!(place.open("/").state().settings(), &chosen);

    // Two that run at once keep each other's.
    let (mut one, mut two) = (place.open("/"), place.open("/"));
    assert_eq!(one.run(Command::Set(LIGHT)), Ok(()));
    let zen = Setting::Palette(Palette::Zen);
    assert_eq!(two.run(Command::Set(zen)), Ok(()));
    one.finish(SOON);
    two.finish(SOON);
    let last = place.open("/");
    let last = last.state().settings();
    assert_eq!((last.scheme, last.palette), (Scheme::Light, Palette::Zen));
}

#[test]
fn settings_that_are_damaged_or_newer_cost_only_what_cannot_be_read() {
    let place = Place::new("odd-settings", Store::new(4, |it| it));
    let file = place.folders().settings.join("settings.json");
    fs::create_dir_all(place.folders().settings).unwrap();
    fs::write(&file, r#"{"palette":"neon","scheme":"dark","newer":[1]}"#).unwrap();
    let (_, left) = Disk::open(&place.folders(), &place.service.client());
    assert_eq!(left.settings, Settings::default().with(DARK));
    assert_eq!(left.news, [""; 0]);
    let mut app = place.open("/");
    assert_eq!(app.run(Command::Set(LIGHT)), Ok(()));
    app.finish(SOON);
    let kept: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(kept["newer"][0], 1);
    assert_eq!(
        kept["palette"], "neon",
        "a choice this version can't read stays"
    );

    fs::write(&file, r#"{"palette":"#).unwrap();
    let mut app = place.open("/");
    assert_eq!(app.state().settings(), &Settings::default());
    assert_eq!(app.take_news().len(), 1);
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
    let Role::Check {
        checked: true,
        toggle,
    } = switch.role
    else {
        panic!("{switch:?}");
    };
    run(&mut state, [toggle.unwrap(), Command::Close]);
    assert_eq!(state.focus(), &Focus::Header(InHeader::Settings));
    assert_eq!(hears(&state, Key::Char('s')), None);
    assert_eq!(state.check(&Command::ShowSettings), Ok::<_, Refusal>(()));
}
