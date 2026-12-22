//! Moments as a clock in a given zone shows them, and back.

use mikoshi_domain::error::Error;
use mikoshi_domain::time::{LocalTime, Timestamp, Zone};

#[test]
fn a_moment_is_shown_in_the_zone_it_is_given_and_read_back() {
    let new_york = Zone::named("America/New_York").unwrap();
    let kolkata = Zone::named("Asia/Kolkata").unwrap();
    for (moment, zone, shown) in [
        ("2026-01-01T05:00:00Z", &Zone::UTC, "2026-01-01 05:00"),
        ("2026-01-01T05:00:00Z", &new_york, "2026-01-01 00:00"),
        ("2026-07-01T04:00:30Z", &new_york, "2026-07-01 00:00:30"),
        ("2025-12-31T18:30:00Z", &kolkata, "2026-01-01 00:00"),
    ] {
        let moment: Timestamp = moment.parse().unwrap();
        let local = moment.local(zone);
        assert_eq!(local.to_string(), shown);
        assert_eq!(shown.parse(), Ok(local));
        assert_eq!(shown.replace(' ', "T").parse(), Ok(local));
        assert_eq!(local.in_zone(zone), Ok(moment));
    }
}

#[test]
fn a_time_the_clock_shows_twice_or_never_is_still_a_moment() {
    let new_york = Zone::named("America/New_York").unwrap();
    for (shown, moment) in [
        ("2026-11-01 01:30", "2026-11-01T05:30:00Z"),
        ("2026-03-08 02:30", "2026-03-08T07:30:00Z"),
    ] {
        let local: LocalTime = shown.parse().unwrap();
        assert_eq!(local.in_zone(&new_york).unwrap().to_string(), moment);
    }
}

#[test]
fn what_is_no_time_or_zone_is_refused() {
    for text in [
        "",
        "2026-01-31",
        "09:30",
        "2026-02-30 09:30",
        "2026-01-31T09:30Z",
    ] {
        let read = text.parse::<LocalTime>();
        assert!(matches!(read, Err(Error::Invalid(_))), "{text:?}: {read:?}");
    }
    assert!(matches!(
        Zone::named("Mars/Olympus"),
        Err(Error::Invalid(_))
    ));
}
