//! Files from outside, on their way to the toolkit: what the system says of a drop, and what came of picking.
//!
//! What a [`Door`] takes in waits for the window's next frame. It comes from any thread, by one of the [`providers`], of
//! which each knows one technology. Every list goes through [`arrive`], which asks the disk what each path is, off the
//! window's thread and within [`FileList::LONGEST`]. No file is opened.

pub mod providers;

use self::providers::Picker;
use crate::bridge;
use crate::window::Handles;
use eframe::egui::Context;
use native_surface::{Ask, AskId, Dialog, Event, FileList, Files, NoFiles, Picking, Point, Unfit};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Whose files they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    /// A person's who dropped them, at a place where the system tells one.
    Drop(Option<Point>),
    /// The dialog's that this ask opened.
    Pick(AskId),
}

/// What waits between the system and the window's next frame, both ways.
#[derive(Default)]
pub struct Door {
    came: Vec<Files>,
    /// Whether egui's input had files over the window.
    is_over: bool,
    /// Whether this window's loop opens dialogs: [`window::open`](crate::open)'s does.
    pub has_picker: bool,
    pub picking: Picking,
}

impl Door {
    /// What came since it was last asked.
    pub fn events(&mut self) -> impl Iterator<Item = Event> + '_ {
        let came = self.came.drain(..).map(Event::Files);
        came.chain(self.picking.answers())
    }

    /// Notes what a drag or a drop does.
    pub fn take(&mut self, files: Files) {
        // Of the places that files pass, a frame needs the last.
        if let (Some(Files::Over(last)), Files::Over(at)) = (self.came.last_mut(), &files) {
            *last = *at;
        } else {
            self.came.push(files);
        }
    }

    /// Notes what came of a drop or a pick.
    pub fn end(&mut self, files: Result<FileList, NoFiles>, by: By) {
        match by {
            By::Drop(at) => self.take(Files::Dropped { files, at }),
            By::Pick(ask) => self.picking.answer(ask, files),
        }
    }

    /// Asks for files or a place, or takes that back with no dialog: see
    /// [`Backend::pick`](native_surface::Backend::pick).
    pub fn pick(&mut self, dialog: Option<Dialog>) {
        self.picking.ask(dialog);
        if !self.has_picker
            && let Some(Ask::Open(_, ask)) = self.picking.due()
        {
            let why = NoFiles::NoPicker("This program has none of its own yet".to_owned());
            self.picking.answer(ask, Err(why));
        }
    }
}

/// Does what the program asked of the system's dialog. The window of `handles` is the one it stands over, where it has some.
pub fn answer(picker: &mut Picker, ctx: &Context, ask: Ask, handles: Option<Handles>) {
    match ask {
        Ask::Open(dialog, ask) => {
            let own = ctx.clone();
            let is_place = dialog.place.is_some();
            picker.open(&dialog, handles, move |list| {
                let by = By::Pick(ask);
                if is_place {
                    // Nothing needs to be there yet, so the disk isn't asked.
                    tell(&own, |door| door.end(list, by));
                } else {
                    arrive(&own, list, by);
                }
            });
        }
        Ask::Close => picker.close(),
    }
}

/// Notes something at the window's door, from any thread, but not within a hook of egui's, which has the door's lock.
pub fn tell(ctx: &Context, note: impl FnOnce(&mut Door)) {
    bridge::with(ctx, |bridge| note(&mut bridge.door));
    ctx.request_repaint();
}

/// Hands the window a list once the disk has said what its files are. It returns at once.
pub fn arrive(ctx: &Context, list: Result<FileList, NoFiles>, by: By) {
    if let Err(why) = look(ctx, list, by) {
        tell(ctx, |door| door.end(Err(why), by));
    }
}

/// Starts to look at a list's files, or says why it can't.
fn look(ctx: &Context, list: Result<FileList, NoFiles>, by: By) -> Result<(), NoFiles> {
    let own = ctx.clone();
    let hand_on = move || {
        let files = list.and_then(|list| looked_at(list, unfit, FileList::LONGEST));
        tell(&own, |door| door.end(files, by));
    };
    let started = thread::Builder::new()
        .name("files".to_owned())
        .spawn(hand_on);
    started
        .map(drop)
        .map_err(|why| NoFiles::Failed(why.to_string()))
}

/// Refuses what is no file. A disk that is gone, such as a server's, may never answer, and no call on it can be ended:
/// it is asked on a thread of its own, which is then left to it.
fn looked_at(
    list: FileList,
    look: impl Fn(&Path) -> Option<Unfit> + Send + 'static,
    longest: Duration,
) -> Result<FileList, NoFiles> {
    let (tell, told) = mpsc::channel();
    let ask = move || _ = tell.send(list.refuse(look));
    let asked = thread::Builder::new().name("disk".to_owned()).spawn(ask);
    asked.map_err(|why| NoFiles::Failed(why.to_string()))?;
    told.recv_timeout(longest).map_err(|_| NoFiles::TooSlow)
}

/// Why a path isn't a file that can be sent, as the system says without opening it. A link is what it leads to.
fn unfit(path: &Path) -> Option<Unfit> {
    match fs::metadata(path) {
        Ok(it) if it.is_file() => None,
        Ok(it) if it.is_dir() => Some(Unfit::Folder),
        Ok(_) => Some(Unfit::NoFile),
        Err(why) if why.kind() == ErrorKind::NotFound => Some(Unfit::Gone),
        Err(_) => Some(Unfit::Hidden),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A disk that never answers, as a server's that is gone, holds nobody up.
    #[test]
    fn a_disk_that_never_answers_is_given_up() {
        let (hold, held) = mpsc::channel::<()>();
        let path = std::env::temp_dir().join("any");
        let list = FileList::new([Ok(path)]).unwrap();
        let held = std::sync::Mutex::new(held);
        let never = move |_: &Path| {
            _ = held.lock().unwrap().recv();
            None
        };
        let looked = looked_at(list, never, Duration::from_millis(20));
        assert_eq!(looked, Err(NoFiles::TooSlow));
        drop(hold);
    }

    /// A window whose loop opens no dialog says so, and doesn't leave the program waiting.
    #[test]
    fn a_window_that_opens_no_dialog_says_so() {
        let mut door = Door::default();
        for _ in 0..2 {
            door.pick(Some(Dialog::files("one")));
            let said: Vec<_> = door.events().collect();
            let is_said =
                |it: &Event| matches!(it, Event::Files(Files::Picked(Err(NoFiles::NoPicker(_)))));
            assert!(said.len() == 1 && is_said(&said[0]), "{said:?}");
        }
    }

    /// Between two frames a drag may pass many places, and only the last is told.
    #[test]
    fn a_frame_hears_the_last_place_of_a_drag() {
        let mut door = Door::default();
        let at = |x: f32| Files::Over(Some(Point::new(x, 0.0)));
        for files in [at(1.0), at(2.0), Files::Left, at(3.0), at(4.0)] {
            door.take(files);
        }
        let said = std::mem::take(&mut door.came);
        assert_eq!(said, [at(2.0), Files::Left, at(4.0)]);
    }
}
