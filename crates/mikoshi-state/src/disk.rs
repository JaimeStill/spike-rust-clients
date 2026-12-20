//! What a client keeps on this machine, and what it finds there when it opens.

use mikoshi_domain::uploads::Order;
use native_sdk::cache::Cache;
use native_sdk::folders::Folders;
use native_sdk::records::Records;
use native_sdk::settings::Settings;
use serde::{Deserialize, Serialize};

use crate::preferences::{Preferences, kept_in};

/// How much fetched content is kept, so that a recording or two needn't come again.
const ROOM: u64 = 1 << 30;

/// Where a client keeps things. Without one of them it works, and what would go there is gone with it.
#[derive(Debug, Clone, Default)]
pub struct Disk {
    /// What the person chose.
    pub settings: Option<Settings>,
    /// The uploads that aren't finished.
    pub records: Option<Records>,
    /// The content a decoder or a player opens.
    pub cache: Option<Cache>,
}

/// An unfinished upload, as it is noted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Noted {
    /// What is sent where, and how far it is.
    pub order: Order,
    /// Whether the person stopped it for now.
    pub is_paused: bool,
}

/// What the client before this one left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Left {
    /// What the person chose.
    pub preferences: Preferences,
    /// The uploads it hadn't finished, by the number each is noted under.
    pub uploads: Vec<(u64, Noted)>,
    /// What to tell the person about it.
    pub news: Vec<String>,
}

impl Disk {
    /// Opens what is in `folders`. What can't be opened is told, and the client does without. It waits for the
    /// disk, so it comes before the window.
    pub fn open(folders: &Folders) -> (Self, Left) {
        let mut left = Left::default();
        let settings = kept_in(&folders.settings);
        match settings.read_now() {
            Ok(values) => {
                left.preferences = Preferences::read(&values);
                if values.is_damaged() {
                    let told = "The settings were damaged, so they are the usual ones.";
                    left.news.push(told.to_owned());
                }
            }
            Err(error) => left.news.push(format!("No settings: {error}.")),
        }
        let records = match Records::open(&folders.state.join("uploads")) {
            Ok((records, uploads)) => {
                left.uploads = uploads;
                Some(records)
            }
            Err(error) => {
                let told = format!("Uploads won't go on after a restart: {error}.");
                left.news.push(told);
                None
            }
        };
        let disk = Self {
            settings: Some(settings),
            records,
            cache: Some(Cache::new(folders.cache.join("content"), ROOM)),
        };
        (disk, left)
    }
}
