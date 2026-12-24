//! What a person reads when the claim on being the one copy is in trouble, word for word.

use std::io::Error;
use std::time::Duration;

use mikoshi_app::claim::{told, why};
use native_lifecycle::instance::Trouble;
use native_lifecycle::lifecycle::Failure;

#[test]
fn each_trouble_with_the_claim_says_what_it_means_for_the_person() {
    assert_eq!(
        told(&Trouble::Unclaimed(Error::other("no room"))),
        "Mikoshi couldn't make sure it runs only once (no room), so another copy opened now could overwrite your settings."
    );
    assert_eq!(
        told(&Trouble::Unheard(Error::other("no room"))),
        "Opening Mikoshi again won't bring this window to the front (no room)."
    );
    assert_eq!(
        why(&Failure::Unanswered(Duration::from_secs(10))),
        "Mikoshi is already running, and didn't come to the front within 10 s; close it, or end it if it no longer answers"
    );
    assert_eq!(why(&Failure::Failed("as it says".to_owned())), "as it says");
}
