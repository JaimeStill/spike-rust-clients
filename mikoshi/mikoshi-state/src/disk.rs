//! What a client keeps on this machine, and what it finds there when it opens.

use mikoshi_domain::error::Error;
use mikoshi_domain::uploads::Order;
use native_http::cache::Cache;
use native_http::client::Client;
use native_http::copies::{Copies, Limits};
use native_http::folders::Folders;
use native_http::leftovers::Leftovers;
use native_http::records::Records;
use native_http::settings::{Format, SettingsFile, Values};
use serde::{Deserialize, Serialize};

use crate::location::Location;
use crate::settings::{Settings, kept_in};

/// How much fetched content is kept, beside one recording or other file that is over an eighth of this.
const ROOM: u64 = 1 << 30;

/// The name a service's place is kept under, in its file.
const PLACE: &str = "place";

/// Where a client keeps things, for the one service it was opened for, whose client it carries. An
/// [`App`](crate::app::App) takes its client from here, so that what is kept for one service is never sent to
/// another. Without one of the places it works, and what would go there is gone with it.
#[derive(Debug, Clone)]
pub struct Disk {
    client: Client,
    /// What the person chose.
    pub settings: Option<SettingsFile>,
    /// Where the client was left at one service.
    pub place: Option<SettingsFile>,
    /// The uploads to one service that aren't finished.
    pub records: Option<Records>,
    /// What is half written where a person saves.
    pub leftovers: Option<Leftovers>,
    /// The content a decoder or a player opens.
    pub cache: Option<Cache>,
    /// The copies that the person's own programs open.
    pub copies: Option<Copies>,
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
    /// Where it was.
    pub place: Location,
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
            place: None,
            records: None,
            leftovers: None,
            cache: None,
            copies: None,
        }
    }

    /// The client of the service this was opened for.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// Opens what is in `folders` for the service that `client` reaches, which has to be the one the app gets. What
    /// can't be opened is told, and the client does without. It waits for the disk, so it comes before the window.
    ///
    /// The uploads are kept apart by service, since a file goes to the one it was picked for and to no other. So is
    /// where the client was left, which is a place of one service. Those of another stay as they are until that one is
    /// used again. The settings are about this client, the saves about this machine, and the content is looked up by
    /// its digest, so those are shared.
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
            Err(error) => {
                let why = Error::from(error);
                left.news
                    .push(format!("Your settings couldn't be read. {why}"));
            }
        }
        let place = place_in(folders, &client.service());
        match place.read_now() {
            Ok(values) => {
                let kept: Option<String> = values.get(PLACE);
                left.place = kept.map_or(Location::HOME, |it| Location::read(&it).to_keep());
                if values.is_damaged() {
                    let told = "Where you left off last time couldn't be read.";
                    left.news.push(told.to_owned());
                }
            }
            Err(error) => {
                let why = Error::from(error);
                let told = format!("Where you leave off won't be kept. {why}");
                left.news.push(told);
            }
        }
        let records = match Records::open(&folders.state.join("uploads").join(client.service())) {
            Ok((records, uploads)) => {
                left.uploads = uploads;
                Some(records)
            }
            Err(error) => {
                let why = Error::from(error);
                let told = format!("Uploads won't go on after a restart. {why}");
                left.news.push(told);
                None
            }
        };
        let disk = Self {
            client,
            settings: Some(settings),
            place: Some(place),
            records,
            // Saving works without, and only a crash then leaves something.
            leftovers: Leftovers::open(&folders.state.join("saves")).ok(),
            cache: Some(Cache::new(folders.cache.join("content"), ROOM)),
            // Not beside the cache, which any program that frees room may empty: a copy that was changed is a person's work.
            copies: Some(Copies::new(folders.state.join("copies"), Limits::default())),
        };
        (disk, left)
    }

    /// Keeps `at` as where the client was left at this service, and of it no more than [`Location::to_keep`] gives, whoever
    /// asks: a search's words reach no file.
    pub async fn keep_place(&self, at: &Location) -> Result<(), Error> {
        let Some(place) = &self.place else {
            return Ok(());
        };
        let at = Values::default().with(PLACE, at.to_keep().to_string());
        place.change(at).await?;
        Ok(())
    }
}

/// The file with where the client was left at `service`.
fn place_in(folders: &Folders, service: &str) -> SettingsFile {
    let format = Format {
        number: 1,
        migrate: |_, values| values,
    };
    let folder = folders.state.join("places").join(service);
    SettingsFile::at(folder.join("place.json"), format)
}
