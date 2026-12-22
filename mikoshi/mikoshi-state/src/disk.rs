//! What a client keeps on this machine, and what it finds there when it opens.

use mikoshi_domain::uploads::Order;
use native_http::cache::Cache;
use native_http::client::Client;
use native_http::folders::Folders;
use native_http::leftovers::Leftovers;
use native_http::records::Records;
use native_http::settings::SettingsFile;
use serde::{Deserialize, Serialize};

use crate::settings::{Settings, kept_in};

/// How much fetched content is kept, so that a recording or two needn't come again.
const ROOM: u64 = 1 << 30;

/// Where a client keeps things, for the one service it was opened for, whose client it carries. An
/// [`App`](crate::app::App) takes its client from here, so that what is kept for one service is never sent to
/// another. Without one of the places it works, and what would go there is gone with it.
#[derive(Debug, Clone)]
pub struct Disk {
    client: Client,
    /// What the person chose.
    pub settings: Option<SettingsFile>,
    /// The uploads to one service that aren't finished.
    pub records: Option<Records>,
    /// What is half written where a person saves.
    pub leftovers: Option<Leftovers>,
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
    pub settings: Settings,
    /// The uploads it hadn't finished, by the number each is noted under.
    pub uploads: Vec<(u64, Noted)>,
    /// What to tell the person about it.
    pub news: Vec<String>,
}

impl Disk {
    /// Keeps nothing on this machine, for the service `client` reaches: for tests, command lines, and a
    /// system that gives the client no folders.
    pub fn none(client: Client) -> Self {
        Self {
            client,
            settings: None,
            records: None,
            leftovers: None,
            cache: None,
        }
    }

    /// The client of the service this was opened for.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Opens what is in `folders` for the service that `client` reaches, which has to be the one the app gets. What
    /// can't be opened is told, and the client does without. It waits for the disk, so it comes before the window.
    ///
    /// The uploads are kept apart by service, since a file goes to the one it was picked for and to no other. Those
    /// of another stay as they are until that one is used again. The settings are about this client, the saves about
    /// this machine, and the content is looked up by its digest, so those are shared.
    pub fn open(folders: &Folders, client: Client) -> (Self, Left) {
        let mut left = Left::default();
        let settings = kept_in(&folders.settings);
        match settings.read_now() {
            Ok(values) => {
                left.settings = Settings::read(&values);
                if values.is_damaged() {
                    let told = "The settings were damaged, so they are the usual ones.";
                    left.news.push(told.to_owned());
                }
            }
            Err(error) => left.news.push(format!("No settings: {error}.")),
        }
        let records = match Records::open(&folders.state.join("uploads").join(client.service())) {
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
            client,
            settings: Some(settings),
            records,
            // Saving works without, and only a crash then leaves something.
            leftovers: Leftovers::open(&folders.state.join("saves")).ok(),
            cache: Some(Cache::new(folders.cache.join("content"), ROOM)),
        };
        (disk, left)
    }
}
