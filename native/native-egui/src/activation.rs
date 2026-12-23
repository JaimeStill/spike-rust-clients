//! Bringing a window to the front on Wayland, by the open standard for it: xdg-activation (staging protocol
//! `xdg_activation_v1`). A compositor raises a surface only for a token it issued to a launch the person made, which
//! the launcher passes on in `XDG_ACTIVATION_TOKEN` (freedesktop's startup notification). A second launch hands its
//! token to the running copy, and the copy activates its own surface with it here.
//!
//! winit 0.30 activates only with tokens it asked for itself, and its `focus_window` does nothing on Wayland, so
//! this speaks the protocol on winit's own connection, by the raw handles eframe gives the window's creation, from the event loop, so that a window that isn't drawn (on another workspace, behind another) is raised too. That is the one
//! `unsafe` of this crate, beside its reason; it goes once winit can activate with a token it is handed.
//!
//! By the same way onto that connection the window is given a name for the desktop's file dialog to stand over it, by
//! xdg-foreign ([`name`]).
//!
//! Each raise binds anew and leaves a `wl_registry` with the compositor for the session, since the protocol can't
//! destroy one: bind once and keep it, if raises become frequent.

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::{self, XdgActivationV1};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exported_v2::{self, ZxdgExportedV2};
use wayland_protocols::xdg::foreign::zv2::client::zxdg_exporter_v2::{self, ZxdgExporterV2};

/// What went wrong, said plainly; a window that can't be raised is no failure of the app.
pub type Why = String;

/// Activates the window of `handles` with `token`, where it is on Wayland, and says whether it did: not where it
/// isn't on Wayland, where the focus already asked for is the system's own way. The handles must be the open
/// window's, on this, the event loop's, thread.
pub fn activate(handles: (RawDisplayHandle, RawWindowHandle), token: &str) -> Result<bool, Why> {
    // The protocol's code panics on a NUL; whatever handed this token over, it is refused here.
    if token.is_empty() || token.contains('\0') {
        return Err("that isn't an activation token".to_owned());
    }
    let Some((connection, surface)) = reach(handles)? else {
        return Ok(false);
    };
    let (globals, queue) =
        registry_queue_init::<Bound>(&connection).map_err(|it| it.to_string())?;
    let activation: XdgActivationV1 = globals
        .bind(&queue.handle(), 1..=1, ())
        .map_err(|it| format!("the compositor has no xdg-activation ({it})"))?;
    activation.activate(token.to_owned(), &surface);
    activation.destroy();
    connection.flush().map_err(|it| it.to_string())?;
    Ok(true)
}

/// The connection and the surface of the window that `handles` names, where it is on Wayland. The handles must be the
/// open window's, on this, the event loop's, thread, and what is made of them must not outlive this turn of the loop.
#[expect(
    unsafe_code,
    reason = "the platform shell's one way onto winit's Wayland connection and surface"
)]
fn reach(
    (display, window): (RawDisplayHandle, RawWindowHandle),
) -> Result<Option<(Connection, WlSurface)>, Why> {
    let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(window)) = (display, window)
    else {
        return Ok(None);
    };
    // SAFETY: the pointer is winit's live `wl_display`, which outlives the window, and a backend made from a foreign
    // display never closes it.
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    // SAFETY: the pointer is the window's live `wl_surface`, on the same connection: the loop lets go of it when the window is asked to close.
    let surface =
        unsafe { ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast()) };
    let surface = surface.map_err(|it| it.to_string())?;
    let surface = WlSurface::from_id(&connection, surface).map_err(|it| it.to_string())?;
    Ok(Some((connection, surface)))
}

/// Names the window of `handles` for another program's to stand over, as the desktop's portal takes it
/// (`parent_window`): on Wayland by xdg-foreign, else by its number on X11. The handles are as for [`activate`]. The
/// name holds for as long as the window does, so it is asked for once: the object that keeps it is left to the
/// connection, and the compositor lets go of it with that.
pub fn name(handles: (RawDisplayHandle, RawWindowHandle)) -> Result<String, Why> {
    match handles.1 {
        RawWindowHandle::Xlib(window) => return Ok(format!("x11:{:x}", window.window)),
        RawWindowHandle::Xcb(window) => return Ok(format!("x11:{:x}", window.window)),
        _ => {}
    }
    let (connection, surface) = reach(handles)?.ok_or("the window has no name for others")?;
    let (globals, mut queue) =
        registry_queue_init::<Named>(&connection).map_err(|it| it.to_string())?;
    let exporter: ZxdgExporterV2 = globals
        .bind(&queue.handle(), 1..=1, ())
        .map_err(|it| format!("the compositor has no xdg-foreign ({it})"))?;
    exporter.export_toplevel(&surface, &queue.handle(), ());
    exporter.destroy();
    let mut named = Named(None);
    queue.roundtrip(&mut named).map_err(|it| it.to_string())?;
    let name = named.0.ok_or("the compositor gave the window no name")?;
    Ok(format!("wayland:{name}"))
}

/// The name that the compositor gives a window.
struct Named(Option<String>);

impl Dispatch<ZxdgExportedV2, ()> for Named {
    fn event(
        named: &mut Self,
        _: &ZxdgExportedV2,
        event: zxdg_exported_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_exported_v2::Event::Handle { handle } = event {
            named.0 = Some(handle);
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Named {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZxdgExporterV2, ()> for Named {
    fn event(
        _: &mut Self,
        _: &ZxdgExporterV2,
        _: zxdg_exporter_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// The state of the queue the activation is bound on, which hears nothing it acts on.
struct Bound;

impl Dispatch<WlRegistry, GlobalListContents> for Bound {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgActivationV1, ()> for Bound {
    fn event(
        _: &mut Self,
        _: &XdgActivationV1,
        _: xdg_activation_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
