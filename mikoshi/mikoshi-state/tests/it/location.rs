//! Places as paths, there and back.

use crate::support::chat::{agent, quiet};
use crate::support::{ROOT, SHARE, conditions, context, item, terms};
use mikoshi_state::location::Location;

#[test]
fn every_place_reads_back_from_its_path() {
    let context = context(SHARE);
    let search = |query, params| Location::Search {
        context,
        terms: terms(query, conditions(params)),
    };
    let session = |agent| Location::Session {
        context,
        session: quiet(),
        agent,
    };
    for (location, path) in [
        (Location::Context(ROOT), "/".to_owned()),
        (Location::Context(context), format!("/contexts/{context}")),
        (
            Location::Item {
                context,
                item: item(1),
            },
            format!("/contexts/{context}/items/{}", item(1)),
        ),
        (search("", &[]), format!("/contexts/{context}/search")),
        (
            search("a & b=é?+%", &[]),
            format!("/contexts/{context}/search?q=a%20%26%20b%3D%C3%A9%3F%2B%25"),
        ),
        (
            search("tape", &[("route[in]", "audio,video"), ("kind[null]", "")]),
            format!(
                "/contexts/{context}/search?q=tape&route%5Bin%5D=audio%2Cvideo&kind%5Bnull%5D="
            ),
        ),
        (
            search("", &[("duration[ge]", "1.5")]),
            format!("/contexts/{context}/search?duration%5Bge%5D=1.5"),
        ),
        (
            Location::Sessions(context),
            format!("/contexts/{context}/chat"),
        ),
        (
            Location::NewChat(context),
            format!("/contexts/{context}/chat/new"),
        ),
        (
            session(None),
            format!("/contexts/{context}/chat/{}", quiet()),
        ),
        (
            session(Some(agent())),
            format!("/contexts/{context}/chat/{}?agent={}", quiet(), agent()),
        ),
        (Location::Signals, "/signals".to_owned()),
    ] {
        assert_eq!(location.to_string(), path);
        assert_eq!(Location::read(&path), location);
    }
}

#[test]
fn a_path_from_the_web_client_is_read() {
    let context = context(SHARE);
    let path = format!("contexts/{context}/search?q=ghost+tape&route[eq]=audio");
    let Location::Search { terms, .. } = Location::read(&path) else {
        panic!("{path}");
    };
    assert_eq!(terms.query.unwrap().as_str(), "ghost tape");
    assert_eq!(terms.conditions, conditions(&[("route[eq]", "audio")]));
    let blank = Location::read(&format!("/contexts/{context}/search?q=+"));
    assert!(matches!(blank, Location::Search { terms, .. } if terms.query.is_none()));
    assert_eq!(Location::read(&format!("/contexts/{ROOT}")), Location::HOME);
}

#[test]
fn a_path_that_leads_nowhere_is_kept_as_it_was() {
    let context = context(SHARE);
    for path in [
        "/nowhere".to_owned(),
        "/contexts/1".to_owned(),
        format!("/contexts/{context}/items"),
        format!("/contexts/{context}/items/x"),
        format!("/contexts/{context}/chat/x"),
        format!("/contexts/{context}/chat/{}?agent=x", quiet()),
        format!("/contexts/{context}/search?route[eq]"),
        format!("/contexts/{context}/search?volume[eq]=1"),
        format!("/contexts/{context}/search?q=%FF"),
        format!("/contexts/{context}/search?route[eq]=a&route[eq]=b"),
    ] {
        let location = Location::read(&path);
        assert!(matches!(location, Location::Unknown(_)), "{path}");
        assert_eq!(location.to_string(), path);
        assert_eq!(location.context(), None);
    }
}
