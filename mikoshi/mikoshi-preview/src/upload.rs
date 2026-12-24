//! Made-up files on their way into a context, for the upload dialog.

use crate::client::Client;
use mikoshi_domain::uploads::{Doing, Now, Placed, Reached, Sent};
use mikoshi_state::command::Command as Asked;
use mikoshi_state::handed::{Handed, NotTaken};
use mikoshi_state::request::{Heard, Listen, Source};
use native_core::error::Error as ServiceError;
use std::path::{Path, PathBuf};

/// What the upload dialog has in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Adding {
    /// Nothing yet.
    Nothing,
    /// Files that were dropped, some of which aren't taken.
    Listed,
    /// Uploads that stand in each way there is.
    Going,
    /// What is left where things went wrong: a file whose context is gone, one that can't be read, called the same as another,
    /// and a system that has no dialog for files.
    Stuck,
    /// As many files as may be dropped at once.
    Most,
}

const NAMES: [&str; 6] = [
    "harbor ledger 1974.pdf",
    "Interview with the harbor master, second tape, recorded on the quay in the rain, side B (restored).wav",
    "warehouse plan.png",
    "minutes.md",
    "crew list.csv",
    "invoice\u{202E}fdp.exe",
];

impl Client {
    /// Has the open upload dialog hold these.
    pub(crate) fn add_files(&mut self, adding: Adding) {
        let folder = Path::new("/home/demo/recordings");
        let paths = |names: &[&str]| names.iter().map(|it| folder.join(it)).collect();
        let files: Vec<PathBuf> = match adding {
            Adding::Nothing => return,
            Adding::Listed => paths(&NAMES),
            Adding::Stuck => {
                self.get_stuck(folder);
                return;
            }
            Adding::Most => (1..=1000)
                .map(|it| folder.join(format!("recording {it:04}.wav")))
                .collect(),
            Adding::Going => {
                let (into, files) = (self.state().selected(), paths(&NAMES[..5]));
                self.ask(Asked::Take(Handed::dropped(files.clone(), Vec::new())));
                self.ask(Asked::Upload(into, files));
                self.stand();
                return;
            }
        };
        let refused = match adding {
            Adding::Listed => vec![NotTaken::new("photographs", "It is a folder")],
            _ => Vec::new(),
        };
        self.ask(Asked::Take(Handed::dropped(files, refused)));
    }

    fn get_stuck(&mut self, folder: &Path) {
        let into = self.state().selected();
        let files: Vec<PathBuf> = ["one/minutes.md", "two/minutes.md", NAMES[1]]
            .map(|it| folder.join(it))
            .to_vec();
        self.ask(Asked::Take(Handed::dropped(files.clone(), Vec::new())));
        self.ask(Asked::Upload(into, files));
        let item = "00000000-0000-0000-0000-000000000092".parse();
        let denied = "can't read /home/demo/recordings/two/minutes.md: Permission denied";
        let heard = [
            None,
            Some(Heard::Failed(ServiceError::File(denied.to_owned()).into())),
            item.ok().map(|it| Heard::Sent(Sent::Homeless(it))),
        ];
        self.hear_each(heard);
        let why = "This system has no dialog for files. To have one, install xdg-desktop-portal and the part of it for \
                   your desktop, such as xdg-desktop-portal-gtk. Files can still be dropped here.";
        self.ask(Asked::Take(Handed::nothing(why.to_owned(), false)));
    }

    /// Has each upload hear what there is for it, in the order they were asked for.
    fn hear_each(&mut self, heard: impl IntoIterator<Item = Option<Heard>>) {
        let ids: Vec<_> = self.state().uploads().iter().map(|it| it.id()).collect();
        for (id, heard) in ids.iter().zip(heard) {
            let is_it = |it: &Listen| matches!(&it.source, Source::Upload(of, _) if of == id);
            let listen = self.state().listens().into_iter().find(is_it);
            if let Some((listen, heard)) = listen.zip(heard) {
                self.hear(&listen, heard);
            }
        }
    }

    /// One is half sent, one failed, one is there, one was there, and one is paused.
    fn stand(&mut self) {
        let sending = |sent| {
            Heard::Upload(Now {
                length: 48_200_000,
                reached: Reached::Nothing,
                kept: Some(sent),
                doing: Doing::Sending(sent),
            })
        };
        let item = "00000000-0000-0000-0000-000000000091".parse();
        let placed = |was_there| {
            let item = item.clone().ok()?;
            Some(Heard::Sent(Sent::Placed(Placed { item, was_there })))
        };
        let lost = ServiceError::Network("the connection was lost".to_owned());
        let heard = [
            Some(sending(18_300_000)),
            Some(Heard::Failed(lost.into())),
            placed(false),
            placed(true),
            Some(sending(31_000_000)),
        ];
        self.hear_each(heard);
        if let Some(last) = self.state().uploads().last().map(|it| it.id()) {
            self.ask(Asked::Pause(last));
        }
    }
}
