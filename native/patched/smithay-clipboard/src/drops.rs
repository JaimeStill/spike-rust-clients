//! Files dropped on a window, heard on the clipboard's own `wl_data_device`.
//!
//! Ours, after smithay-clipboard's pull request 68. See `PATCHED.md`.
use std::collections::HashMap;
use std::ffi::c_void;
use std::io::{self, Error, ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::ptr::NonNull;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use sctk::data_device_manager::data_device::{DataDeviceData, DataDeviceHandler};
use sctk::data_device_manager::data_offer::DragOffer;
use sctk::reexports::calloop::timer::{TimeoutAction, Timer};
use sctk::reexports::calloop::{PostAction, RegistrationToken};
use sctk::reexports::client::protocol::wl_data_device::WlDataDevice;
use sctk::reexports::client::protocol::wl_data_device_manager::DndAction;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{Connection, Proxy, QueueHandle};

use crate::state::{State, set_non_blocking};

const MIME: &str = "text/uri-list";

/// What a drag of files does over a window. A place is in the surface's own
/// logical units.
#[derive(Debug)]
pub enum Drag {
    /// Files are over it, or have moved there.
    Over(f64, f64),
    /// They went, and nothing was dropped.
    Left,
    /// They were dropped there: the list as its source wrote it, or why none
    /// came whole. A list over the limit is `FileTooLarge`, one that takes too
    /// long `TimedOut`, and one that another drop overtook `Interrupted`.
    Dropped(f64, f64, io::Result<Vec<u8>>),
}

/// The most a list may weigh, and the longest its source may take to write it.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub bytes: usize,
    pub time: Duration,
}

pub(crate) struct Target {
    limits: Limits,
    tell: Box<dyn Fn(Drag) + Send + Sync>,
}

// The clipboard is egui-winit's, and its worker hears of every surface of the
// connection. A window is found by its surface's address, which is compared and
// never read.
type Targets = HashMap<usize, Weak<Target>>;
static TARGETS: LazyLock<Mutex<Targets>> = LazyLock::new(Mutex::default);

fn targets() -> MutexGuard<'static, Targets> {
    TARGETS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Hears of the files dropped on one window, for as long as it is kept.
pub struct UriDrops {
    surface: usize,
    _target: Arc<Target>,
}

impl UriDrops {
    /// Hears of those for the window whose `wl_surface` this is. `tell` is
    /// called on the clipboard's thread, which it must not hold up.
    pub fn attach(
        surface: NonNull<c_void>,
        limits: Limits,
        tell: impl Fn(Drag) + Send + Sync + 'static,
    ) -> Self {
        let surface = surface.as_ptr() as usize;
        let target = Arc::new(Target { limits, tell: Box::new(tell) });
        targets().insert(surface, Arc::downgrade(&target));
        Self { surface, _target: target }
    }
}

impl Drop for UriDrops {
    fn drop(&mut self) {
        targets().remove(&self.surface);
    }
}

fn drag(device: &WlDataDevice) -> Option<DragOffer> {
    device.data::<DataDeviceData>()?.drag_offer()
}

/// The window that a drag is over, where it is one of ours and files are
/// offered.
fn target_for(offer: &DragOffer) -> Option<Arc<Target>> {
    let surface = offer.surface.id().as_ptr() as usize;
    let target = targets().get(&surface)?.upgrade()?;
    offer.with_mime_types(|types| types.iter().any(|t| t == MIME)).then_some(target)
}

/// A list that is being read.
pub(crate) struct Transfer {
    reader: RegistrationToken,
    timer: RegistrationToken,
    offer: DragOffer,
    target: Arc<Target>,
}

fn complete(offer: DragOffer, target: &Target, result: io::Result<Vec<u8>>) {
    if offer.inner().is_alive() {
        // To finish without having been told an action is an error of the
        // protocol, which ends the program. Hyprland tells none.
        if result.is_ok() && offer.selected_action == DndAction::Copy {
            offer.finish();
        }
        offer.destroy();
    }
    (target.tell)(Drag::Dropped(offer.x, offer.y, result));
}

impl State {
    fn drag_to(&mut self, device: &WlDataDevice) {
        let Some(offer) = drag(device) else { return };
        let Some(target) = target_for(&offer) else {
            offer.accept_mime_type(offer.serial, None);
            return;
        };
        offer.accept_mime_type(offer.serial, Some(MIME.into()));
        // Never to move: what is dropped stays where it is.
        offer.set_actions(DndAction::Copy, DndAction::Copy);
        (target.tell)(Drag::Over(offer.x, offer.y));
        self.over = Some(target);
    }

    fn drag_left(&mut self) {
        if let Some(target) = self.over.take() {
            (target.tell)(Drag::Left);
        }
    }

    /// Ends the read that goes on, and says how.
    fn end_transfer(&mut self, result: io::Result<Vec<u8>>) {
        if let Some(it) = self.transfer.take() {
            self.loop_handle.remove(it.reader);
            self.loop_handle.remove(it.timer);
            complete(it.offer, &it.target, result);
        }
    }

    /// Reads the list as it comes, since the clipboard waits for no source.
    fn receive(
        &self,
        offer: &DragOffer,
        limits: Limits,
    ) -> io::Result<(RegistrationToken, RegistrationToken)> {
        let pipe = offer.receive(MIME.into())?;
        set_non_blocking(pipe.as_raw_fd())?;
        let mut bytes = Vec::new();
        let reader = self
            .loop_handle
            .insert_source(pipe, move |_, file, state| {
                let mut piece = [0; 8192];
                let result = match (&**file).read(&mut piece) {
                    Ok(0) => Ok(std::mem::take(&mut bytes)),
                    Ok(n) if bytes.len() + n <= limits.bytes => {
                        bytes.extend_from_slice(&piece[..n]);
                        return PostAction::Continue;
                    },
                    Ok(_) => Err(ErrorKind::FileTooLarge.into()),
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {
                        return PostAction::Continue;
                    },
                    Err(e) => Err(e),
                };
                state.end_transfer(result);
                PostAction::Continue
            })
            .map_err(Error::other)?;
        let timer = self
            .loop_handle
            .insert_source(Timer::from_duration(limits.time), |_, _, state| {
                state.end_transfer(Err(ErrorKind::TimedOut.into()));
                TimeoutAction::Drop
            })
            .map_err(|e| {
                self.loop_handle.remove(reader);
                Error::other(e.to_string())
            })?;
        Ok((reader, timer))
    }
}

impl DataDeviceHandler for State {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        device: &WlDataDevice,
        _: f64,
        _: f64,
        _: &WlSurface,
    ) {
        self.drag_left();
        self.drag_to(device);
    }

    // It accepts again at each move: by pull request 68, a late refusal from the
    // surface before can clear the action that Mutter chose at the enter.
    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        device: &WlDataDevice,
        _: f64,
        _: f64,
    ) {
        self.drag_to(device);
    }

    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, device: &WlDataDevice) {
        let Some(offer) = drag(device) else { return };
        // An action that wasn't asked for, such as to move, is no drop. None told is
        // taken for copy, since Hyprland tells none.
        if !offer.selected_action.is_empty() && offer.selected_action != DndAction::Copy {
            self.drag_left();
        }
        let Some(target) = self.over.take() else {
            offer.destroy();
            return;
        };
        self.end_transfer(Err(ErrorKind::Interrupted.into()));
        match self.receive(&offer, target.limits) {
            Ok((reader, timer)) => {
                self.transfer = Some(Transfer { reader, timer, offer, target })
            },
            Err(e) => complete(offer, &target, Err(e)),
        }
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        self.drag_left();
    }

    // The selection is finished and ready to be used.
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}
