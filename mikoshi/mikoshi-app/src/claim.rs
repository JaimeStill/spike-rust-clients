//! The words for what becomes of the claim on being the one copy, which `native-lifecycle` hands out as data.
//!
//! **Owns** those words, and keeps nothing.

use mikoshi_screens::screen::TITLE;
use native_lifecycle::instance::Trouble;
use native_lifecycle::lifecycle::Failure;

/// What a person is told of a claim that something is wrong with, though the app runs.
pub fn told(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Unclaimed(error) => format!(
            "{TITLE} couldn't make sure it runs only once ({error}), so another copy opened now could overwrite your settings."
        ),
        Trouble::Unheard(error) => {
            format!("Opening {TITLE} again won't bring this window to the front ({error}).")
        }
    }
}

/// Why the app didn't start, or didn't shut down whole.
pub fn why(failure: &Failure) -> String {
    match failure {
        Failure::Unanswered(within) => format!(
            "{TITLE} is already running, and didn't come to the front within {} s; close it, or end it if it no longer answers",
            within.as_secs()
        ),
        other => other.to_string(),
    }
}
