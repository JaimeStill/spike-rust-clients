//! The time zone that the app opens in, through the root's own pieces: the one the machine is set to, and UTC with a word
//! about it where that can't be read.

use std::process::Command as Process;
use std::sync::Arc;

use mikoshi_app::root::leave;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::search::Conditions;
use native_lifecycle::lifecycle::Ended;

use mikoshi_domain::time::Timestamp;
use mikoshi_fixture::server::Service as Server;
use mikoshi_state::app::App;
use mikoshi_state::command::{Command, Field, FilterEdit, NoticeKey, Task};
use mikoshi_state::location::{Location, Terms};

use crate::shutdown::{composed, folders};

/// The zones of New York and Tokyo by their rules, as POSIX writes them. Names would be looked up in the machine's own
/// database, which not each machine has.
const NEW_YORK: &str = "EST5EDT,M3.2.0,M11.1.0";
const TOKYO: &str = "JST-9";

/// The name of what runs in a process of its own, whose `TZ` is what is tried.
const INNER: &str = "zone::one_process_opens_in_its_zone";

/// What a process that opens the app with `TZ` set to `zone` says of times: a moment as it is shown, the search that a
/// typed time is sent as, and the notice of the zone.
fn opened_with(zone: &str) -> [String; 3] {
    let ran = Process::new(std::env::current_exe().unwrap_or_default())
        .args(["--exact", INNER, "--ignored", "--nocapture"])
        .env("TZ", zone)
        .output()
        .unwrap_or_else(|it| panic!("{it}"));
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(ran.status.success(), "{said}");
    ["shown", "sent", "notice"].map(|of| {
        let mut lines = said.lines();
        let line = lines.find_map(|it| it.split_once(&format!("{of}: ")));
        line.unwrap_or_else(|| panic!("{of}: {said}")).1.to_owned()
    })
}

#[test]
fn a_time_is_shown_and_sent_in_the_zone_the_machine_is_set_to() {
    for (zone, shown, sent) in [
        (NEW_YORK, "2026-07-01 08:00", "2026-07-01T16:30:00Z"),
        (TOKYO, "2026-07-01 21:00", "2026-07-01T03:30:00Z"),
    ] {
        let [has_shown, has_sent, notice] = opened_with(zone);
        assert_eq!(has_shown, shown, "{zone}");
        assert!(has_sent.contains(sent), "{zone}: {has_sent}");
        assert_eq!(notice, "None", "{zone}");
    }
}

#[test]
fn without_a_zone_to_read_it_is_utc_and_a_notice_says_so() {
    let [shown, sent, notice] = opened_with("Nowhere/At_All");
    assert_eq!(shown, "2026-07-01 12:00");
    assert!(sent.contains("2026-07-01T12:30:00Z"), "{sent}");
    let told = "Times are shown and typed in UTC, since this machine's time zone can't be read.";
    assert_eq!(notice, format!("Some({told:?})"));
}

/// Prints what [`opened_with`] reads, in the zone that this process was given.
#[test]
#[ignore = "`opened_with` runs it, in a process with a zone of its own"]
fn one_process_opens_in_its_zone() {
    let zone = std::env::var("TZ").unwrap();
    let server = Server::routed(|_| (404, String::new()));
    let short: String = zone.chars().take_while(char::is_ascii_alphabetic).collect();
    let folders = folders(&format!("zone-{short}"));
    let (lifecycle, state) = composed(&folders, &server, Arc::new(|| {}));
    let (lent, home) = (state.for_("window"), state.clone());
    let window = || {
        let mut app: App = lent.take();
        let moment: Timestamp = "2026-07-01T12:00:00Z".parse().unwrap();
        let noon = moment.local(app.state().zone());
        println!("shown: {noon}");
        for command in [
            Command::Open(Location::Search {
                context: ContextId::ROOT,
                terms: Terms::new("a", Conditions::default()).unwrap(),
            }),
            Command::Begin(Task::FilterSearch),
            Command::EditFilter(FilterEdit::Add),
            Command::EditFilter(FilterEdit::Field(0, "created_at".to_owned())),
            Command::Write(Field::Condition(0), "2026-07-01 12:30".to_owned()),
        ] {
            assert_eq!(app.run(command.clone()), Ok(()), "{command:?}");
        }
        let state = app.state();
        let sent = state.dialog().unwrap().command(state.zone());
        println!("sent: {sent:?}");
        let notice = state.notices().get(&NoticeKey::Zone);
        println!("notice: {:?}", notice.map(|it| &it.text));
        // Its keeper wants the app back.
        home.put(app);
    };
    let ended = lifecycle.run("window", window);
    assert!(matches!(&ended, Ended::Ran((), failures) if failures.is_empty()));
    // As the app does: the client's threads may still run.
    leave(0);
}
