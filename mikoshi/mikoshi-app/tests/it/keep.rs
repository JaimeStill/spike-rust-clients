//! What the person chose last reaches the disk when the app shuts down, though the window closed at once.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mikoshi_app::root::keep_last;
use mikoshi_domain::time::Zone;
use mikoshi_fixture::server::{Service as Server, runtime};
use mikoshi_state::app::App;
use mikoshi_state::command::Command;
use mikoshi_state::disk::Disk;
use mikoshi_state::location::Location;
use mikoshi_state::service::Options;
use mikoshi_state::settings::{self, Scheme, SetName, Setting};
use mikoshi_state::state::Start;
use native_http::folders::Folders;

use crate::shutdown::in_its_own_process;

fn folders(name: &str) -> Folders {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    _ = fs::remove_dir_all(&folder);
    Folders {
        settings: folder.join("settings"),
        state: folder.join("state"),
        cache: folder.join("cache"),
        data: folder.join("data"),
    }
}

fn open(folders: &Folders, server: &Server) -> App {
    let (disk, left) = Disk::open(folders, server.client());
    let start = Start {
        left,
        is_live: false,
        ..Start::in_zone(Zone::UTC)
    };
    App::new(disk, Arc::new(runtime()), start, Options::default(), || {})
}

#[test]
fn the_last_choices_are_written_before_the_app_lets_go() {
    let name = "keep::the_last_choices_are_written_before_the_app_lets_go";
    in_its_own_process(name, write_the_last_choices);
}

fn write_the_last_choices() {
    let server = Server::routed(|_| (404, String::new()));
    let folders = folders("keep");
    let forest = Setting::Palette(SetName::new("everforest"));
    for _ in 0..20 {
        let mut app = open(&folders, &server);
        assert_eq!(
            app.run(Command::Settings(settings::Command::Set(Setting::Scheme(
                Scheme::Light
            )))),
            Ok(())
        );
        assert!(keep_last(&mut app, Duration::from_secs(10)));
        drop(app);
        let mut app = open(&folders, &server);
        // Closed the moment after the choices, as a person closes the window.
        assert_eq!(
            app.run(Command::Settings(settings::Command::Set(forest.clone()))),
            Ok(())
        );
        assert_eq!(
            app.run(Command::Settings(settings::Command::Set(Setting::Scheme(
                Scheme::Dark
            )))),
            Ok(())
        );
        assert!(app.state().is_keeping());
        assert!(keep_last(&mut app, Duration::from_secs(10)));
        assert!(!app.state().is_keeping());
        drop(app);
        let (_, left) = Disk::open(&folders, server.client());
        assert_eq!(left.settings.scheme, Scheme::Dark);
        assert_eq!(left.settings.palette, SetName::new("everforest"));
    }
}

#[test]
fn a_place_that_is_late_is_no_choice_that_was_lost() {
    let name = "keep::a_place_that_is_late_is_no_choice_that_was_lost";
    in_its_own_process(name, leave_a_place_late);
}

fn leave_a_place_late() {
    let server = Server::routed(|_| (404, String::new()));
    let folders = folders("late");
    let mut app = open(&folders, &server);
    assert_eq!(app.run(Command::Open(Location::Signals)), Ok(()));
    assert!(app.state().is_keeping());
    assert!(keep_last(&mut app, Duration::ZERO));
    let dark = settings::Command::Set(Setting::Scheme(Scheme::Dark));
    assert_eq!(app.run(Command::Settings(dark)), Ok(()));
    assert!(!keep_last(&mut app, Duration::ZERO));
}

#[test]
fn a_disk_that_refuses_the_write_does_not_hold_up_the_shutdown() {
    let name = "keep::a_disk_that_refuses_the_write_does_not_hold_up_the_shutdown";
    in_its_own_process(name, write_where_nothing_can_be);
}

fn write_where_nothing_can_be() {
    let server = Server::routed(|_| (404, String::new()));
    let folders = folders("refused");
    // The settings folder is a file, so nothing can be written in it.
    let made = fs::create_dir_all(folders.settings.with_file_name(""));
    let written = made.and_then(|()| fs::write(&folders.settings, b""));
    assert!(written.is_ok(), "{written:?}");
    let mut app = open(&folders, &server);
    assert_eq!(
        app.run(Command::Settings(settings::Command::Set(Setting::Scheme(
            Scheme::Dark
        )))),
        Ok(())
    );
    assert!(keep_last(&mut app, Duration::from_secs(10)));
    assert!(
        app.state().settings_trouble().is_some(),
        "and the person is told"
    );
}
