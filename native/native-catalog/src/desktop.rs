//! What the desktop says of its own faces, read as a browser on the same desktop reads it: from the XDG desktop
//! portal's Settings interface (`org.freedesktop.portal.Settings`), the open standard a sandboxed or desktop program
//! asks, which a GNOME, GTK or KDE portal answers from the desktop's own settings.

use crate::Desktop;
use std::time::Duration;

/// How long the portal is waited for: it answers in a few milliseconds, and a desktop without one never.
pub const PORTAL_TIME: Duration = Duration::from_millis(500);

/// The variable that says the desktop's monospace face where no portal can, such as in a capture's sandbox, in the
/// portal's own form: `Adwaita Mono 11`.
pub const MONOSPACE_VARIABLE: &str = "NATIVE_DESKTOP_MONOSPACE";

/// The desktop's monospace face, by [`MONOSPACE_VARIABLE`] or else the portal; nothing where neither says.
pub fn desktop() -> Desktop {
    let said = std::env::var(MONOSPACE_VARIABLE)
        .ok()
        .filter(|it| !it.is_empty());
    let read = || read("org.gnome.desktop.interface", "monospace-font-name");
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
fn read(namespace: &str, key: &str) -> Option<String> {
    use zbus::blocking::connection::Builder;
    use zbus::zvariant::OwnedValue;
    let connection = Builder::session()
        .ok()?
        .method_timeout(PORTAL_TIME)
        .build()
        .ok()?;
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
fn read(_namespace: &str, _key: &str) -> Option<String> {
    None
}
