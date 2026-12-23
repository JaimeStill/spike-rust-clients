//! Files from outside, on their way to the toolkit: what the system says of a drop, and what came of picking.
//!
//! What a [`Door`] takes in waits for the window's next frame. It comes from any thread: on Wayland from the
//! clipboard's (see `patched/smithay-clipboard`), elsewhere with egui's input, and from the system's dialog
//! (`pick.rs`). Every list goes through [`arrive`], which asks the disk what each path is, off the window's thread and
//! within [`FileList::LONGEST`]. No file is opened.

use crate::bridge;
use eframe::egui::{Context, RawInput};
use native_toolkit::{Event, FileList, Files, NoFiles, Point, Unfit};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// What the program asks of the system's dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Open it, by this title. Its answer names the ask.
    Open(String, u64),
    /// Close it.
    Close,
}

/// Whose files they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Drop,
    /// The dialog that this ask opened.
    Pick(u64),
}

/// What waits between the system and the window's next frame, both ways.
#[derive(Default)]
pub struct Door {
    came: Vec<Files>,
    /// Whether egui's input had files over the window.
    is_over: bool,
    /// Whether this window's loop opens dialogs: [`window::open`](crate::open)'s does.
    pub has_picker: bool,
    /// The ask that waits for its answer, and how many there have been.
    open: Option<u64>,
    asks: u64,
    ask: Option<Ask>,
}

impl Door {
    /// What came since it was last asked.
    pub fn events(&mut self) -> impl Iterator<Item = Event> + '_ {
        self.came.drain(..).map(Event::Files)
    }

    /// Notes what came. An answer ends its ask, and one that nobody waits for any more is dropped, such as from a dialog
    /// that the system couldn't close.
    pub fn take(&mut self, files: Files, by: By) {
        if let By::Pick(ask) = by
            && self.open.take_if(|open| *open == ask).is_none()
        {
            return;
        }
        // Of the places that files pass, a frame needs the last.
        if let (Some(Files::Over(last)), Files::Over(at)) = (self.came.last_mut(), &files) {
            *last = *at;
        } else {
            self.came.push(files);
        }
    }

    /// Asks for files to be picked, or takes that back with no title: see
    /// [`Backend::pick`](native_toolkit::Backend::pick).
    pub fn pick(&mut self, title: Option<&str>) {
        match (title, self.open) {
            (Some(title), None) => {
                self.asks += 1;
                self.open = Some(self.asks);
                if self.has_picker {
                    self.ask = Some(Ask::Open(title.to_owned(), self.asks));
                } else {
                    let why = NoFiles::NoPicker("none is built in here".to_owned());
                    self.take(Files::None(why), By::Pick(self.asks));
                }
            }
            (None, Some(open)) => {
                // Where the dialog wasn't opened yet, there is none to close.
                let is_shown = !matches!(self.ask.take(), Some(Ask::Open(..)));
                self.ask = is_shown.then_some(Ask::Close);
                self.take(Files::None(NoFiles::Cancelled), By::Pick(open));
            }
            _ => {}
        }
    }

    /// What the window's loop is to do, once.
    pub fn ask(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    /// Takes what X11, Windows and macOS say by winit, which tells no place.
    pub fn hear(&mut self, ctx: &Context, input: &mut RawInput) {
        let dropped = std::mem::take(&mut input.dropped_files);
        let is_over = !input.hovered_files.is_empty();
        let was_over = std::mem::replace(&mut self.is_over, is_over);
        if !dropped.is_empty() {
            let paths = dropped.iter().map(|it| it.path().to_owned());
            let list = FileList::from_paths(paths);
            if let Err(why) = look(ctx, list, None, By::Drop) {
                self.take(why, By::Drop);
            }
        } else if is_over && !was_over {
            self.take(Files::Over(None), By::Drop);
        } else if was_over && !is_over {
            self.take(Files::Left, By::Drop);
        }
    }
}

/// Hands the window what came, from any thread, but not within a hook of egui's, which has the door's lock.
pub fn tell(ctx: &Context, files: Files, by: By) {
    bridge::with(ctx, |bridge| bridge.door.take(files, by));
    ctx.request_repaint();
}

/// Hands the window a list as [`tell`] does, once the disk has said what its files are. It returns at once.
pub fn arrive(ctx: &Context, list: Result<FileList, NoFiles>, at: Option<Point>, by: By) {
    if let Err(why) = look(ctx, list, at, by) {
        tell(ctx, why, by);
    }
}

/// Starts to look at a list's files, or says why it can't.
fn look(
    ctx: &Context,
    list: Result<FileList, NoFiles>,
    at: Option<Point>,
    by: By,
) -> Result<(), Files> {
    let own = ctx.clone();
    let hand_on = move || {
        let files = match list.and_then(|list| looked_at(list, unfit, FileList::LONGEST)) {
            Ok(list) => Files::Came { list, at },
            Err(why) => Files::None(why),
        };
        tell(&own, files, by);
    };
    let started = thread::Builder::new()
        .name("files".to_owned())
        .spawn(hand_on);
    let failed = |why: std::io::Error| Files::None(NoFiles::Failed(why.to_string()));
    started.map(drop).map_err(failed)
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
        let list = FileList::from_paths([path]).unwrap();
        let held = std::sync::Mutex::new(held);
        let never = move |_: &Path| {
            _ = held.lock().unwrap().recv();
            None
        };
        let looked = looked_at(list, never, Duration::from_millis(20));
        assert_eq!(looked, Err(NoFiles::TooSlow));
        drop(hold);
    }

    /// A dialog that was given up may answer late, where the system can't close it: its files aren't the next one's.
    #[test]
    fn an_answer_is_for_its_own_ask_alone() {
        let mut door = Door {
            has_picker: true,
            ..Door::default()
        };
        let events = |door: &mut Door| door.events().count();
        door.pick(Some("one"));
        let Some(Ask::Open(title, first)) = door.ask() else {
            panic!("nothing was asked");
        };
        assert_eq!((title.as_str(), door.ask()), ("one", None), "asked once");
        door.pick(None);
        assert_eq!(door.ask(), Some(Ask::Close));
        assert_eq!(events(&mut door), 1, "it is cancelled");
        door.pick(Some("two"));
        let Some(Ask::Open(_, second)) = door.ask() else {
            panic!("nothing was asked after it");
        };
        let empty = Files::None(NoFiles::Empty);
        door.take(empty.clone(), By::Pick(first));
        assert_eq!(events(&mut door), 0, "the first answers late");
        for times in [1, 0] {
            door.take(empty.clone(), By::Pick(second));
            assert_eq!(events(&mut door), times);
        }
        // Taken back before the window's loop has opened it, there is nothing to close.
        door.pick(Some("three"));
        door.pick(None);
        assert_eq!((door.ask(), events(&mut door)), (None, 1));
    }

    /// A window whose loop opens no dialog says so, and doesn't leave the program waiting.
    #[test]
    fn a_window_that_opens_no_dialog_says_so() {
        let mut door = Door::default();
        for _ in 0..2 {
            door.pick(Some("one"));
            let said: Vec<_> = door.events().collect();
            let is_said =
                |it: &Event| matches!(it, Event::Files(Files::None(NoFiles::NoPicker(_))));
            assert!(said.len() == 1 && is_said(&said[0]), "{said:?}");
        }
    }

    /// Between two frames a drag may pass many places, and only the last is told.
    #[test]
    fn a_frame_hears_the_last_place_of_a_drag() {
        let mut door = Door::default();
        let at = |x: f32| Files::Over(Some(Point::new(x, 0.0)));
        for files in [at(1.0), at(2.0), Files::Left, at(3.0), at(4.0)] {
            door.take(files, By::Drop);
        }
        let said = std::mem::take(&mut door.came);
        assert_eq!(said, [at(2.0), Files::Left, at(4.0)]);
    }
}
