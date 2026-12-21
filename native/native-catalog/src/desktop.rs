//! What the desktop says of its own faces, read as a browser on the same desktop reads it: from the XDG desktop
//! portal's Settings interface (`org.freedesktop.portal.Settings`), the open standard a sandboxed or desktop program
//! asks, which a GNOME, GTK or KDE portal answers from the desktop's own settings.

use crate::Desktop;
use std::time::Duration;

/// How long the portal is waited for, all of it: connecting to the session bus, authenticating, and the call. It
/// answers in a few milliseconds, and a desktop without one never; a bus that takes the connection and never
/// answers is given up on at this limit, and the asking is left to end on its own thread.
pub const PORTAL_TIME: Duration = Duration::from_millis(500);

/// The variable that says the desktop's monospace face where no portal can, such as in a capture's sandbox, in the
/// portal's own form: `Adwaita Mono 11`.
pub const MONOSPACE_VARIABLE: &str = "NATIVE_DESKTOP_MONOSPACE";

/// The desktop's monospace face, by [`MONOSPACE_VARIABLE`] or else the portal; nothing where neither says.
pub fn desktop() -> Desktop {
    let said = std::env::var(MONOSPACE_VARIABLE)
        .ok()
        .filter(|it| !it.is_empty());
    let read = || {
        within(PORTAL_TIME, || {
            read(None, "org.gnome.desktop.interface", "monospace-font-name")
        })
    };
    Desktop {
        monospace: said.or_else(read).map(|it| family(&it)),
    }
}

/// A font name as GNOME's settings write it, `Adwaita Mono 11`, without its size.
pub fn family(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let sized = words.last().is_some_and(|it| it.parse::<f32>().is_ok());
    let words = if sized {
        &words[..words.len() - 1]
    } else {
        &words[..]
    };
    words.join(" ")
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn read(bus: Option<&str>, namespace: &str, key: &str) -> Option<String> {
    use zbus::blocking::connection::Builder;
    use zbus::zvariant::OwnedValue;
    let builder = match bus {
        Some(address) => Builder::address(address),
        None => Builder::session(),
    };
    let connection = builder.ok()?.method_timeout(PORTAL_TIME).build().ok()?;
    let reply = connection
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "ReadOne",
            &(namespace, key),
        )
        .ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    String::try_from(value).ok().filter(|it| !it.is_empty())
}

#[cfg(not(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
)))]
fn read(_bus: Option<&str>, _namespace: &str, _key: &str) -> Option<String> {
    None
}

/// What `ask` answers within `limit`, asked on a thread of its own, which is left to end by itself after it.
fn within(
    limit: Duration,
    ask: impl FnOnce() -> Option<String> + Send + 'static,
) -> Option<String> {
    let (tell, told) = std::sync::mpsc::channel();
    let thread = std::thread::Builder::new()
        .name("portal".to_owned())
        .spawn(move || {
            _ = tell.send(ask());
        });
    thread.ok()?;
    told.recv_timeout(limit).ok().flatten()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::linux::net::SocketAddrExt as _;
    use std::os::unix::net::{SocketAddr, UnixListener};
    use std::time::Instant;

    /// A session bus that takes the connection and never says a word, not even to authenticate.
    #[test]
    fn a_bus_that_never_answers_is_given_up_on_at_the_portal_s_limit() {
        let name = format!("native-catalog-silent-{}", std::process::id());
        let address = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let _silent = UnixListener::bind_addr(&address).unwrap();
        let bus = format!("unix:abstract={name}");
        let start = Instant::now();
        let said = within(PORTAL_TIME, move || {
            read(
                Some(&bus),
                "org.gnome.desktop.interface",
                "monospace-font-name",
            )
        });
        let took = start.elapsed();
        assert_eq!(said, None);
        assert!(took < PORTAL_TIME + Duration::from_millis(250), "{took:?}");
    }
}
