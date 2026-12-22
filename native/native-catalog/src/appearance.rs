//! Whether the system prefers light or dark, as the XDG desktop portal says it: `color-scheme` of
//! `org.freedesktop.appearance`, which a browser on the same desktop reads for `prefers-color-scheme`, and the
//! portal's `SettingChanged` signal once it changes.
//!
//! Where there is no portal, as on Windows and macOS, nothing is told: the backend's window says it there.

use native_tokens::Scheme;

/// Follows the system's scheme on a thread of its own: tells it as it is now, and then each time it changes, until
/// `tell` returns false or what this returns is dropped. Where nothing answers, it tells nothing and holds nothing up.
pub fn follow_scheme(tell: impl Fn(Scheme) -> bool + Send + 'static) -> Following {
    let following = Following::default();
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    portal::spawn(None, &following.0, tell);
    #[cfg(not(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )))]
    drop(tell);
    following
}

/// What follows the system's scheme, until it is dropped. Dropping it never waits: a bus that never answered its
/// connection is left to its thread.
#[derive(Debug, Default)]
pub struct Following(
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    portal::Kept,
);

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod portal {
    use super::{Following, Scheme};
    use crate::PORTAL_TIME;
    use std::sync::{Arc, Mutex, PoisonError};
    use zbus::blocking::connection::Builder;
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::OwnedValue;

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    /// The connection that is followed on, once there is one, and whether it is over.
    #[derive(Debug, Default)]
    pub(super) struct At {
        connection: Option<Connection>,
        is_over: bool,
    }

    pub(super) type Kept = Arc<Mutex<At>>;

    impl Drop for Following {
        /// Closes the connection, which ends the wait for the next signal on it.
        fn drop(&mut self) {
            let mut at = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            at.is_over = true;
            if let Some(connection) = at.connection.take() {
                _ = connection.close();
            }
        }
    }

    /// The portal's value as a scheme: 1 prefers dark, 2 light, and 0 has no preference, which a browser takes as
    /// light.
    fn scheme(value: OwnedValue) -> Option<Scheme> {
        let value = u32::try_from(value).ok()?;
        Some(if value == 1 {
            Scheme::Dark
        } else {
            Scheme::Light
        })
    }

    /// Follows on a thread, over `builder`'s connection, or the session bus's.
    pub(super) fn spawn(
        builder: Option<Builder<'static>>,
        kept: &Kept,
        tell: impl Fn(Scheme) -> bool + Send + 'static,
    ) {
        let kept = Arc::clone(kept);
        // Without a thread, the scheme stays as the program starts with it.
        _ = std::thread::Builder::new()
            .name("scheme".to_owned())
            .spawn(move || _ = follow(builder, &kept, &tell));
    }

    fn follow(
        builder: Option<Builder<'static>>,
        kept: &Kept,
        tell: &impl Fn(Scheme) -> bool,
    ) -> zbus::Result<()> {
        let builder = builder.map_or_else(Builder::session, Ok)?;
        let connection = builder.method_timeout(PORTAL_TIME).build()?;
        {
            let mut at = kept.lock().unwrap_or_else(PoisonError::into_inner);
            if at.is_over {
                return connection.close();
            }
            at.connection = Some(connection.clone());
        }
        let settings = Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )?;
        // Listened to before it is read, so that no change between the two is missed.
        let changes = settings.receive_signal("SettingChanged")?;
        let now: OwnedValue = settings.call("ReadOne", &(NAMESPACE, KEY))?;
        if !scheme(now).is_none_or(tell) {
            return Ok(());
        }
        for change in changes {
            let body = change.body();
            let Ok((namespace, key, value)) = body.deserialize::<(String, String, OwnedValue)>()
            else {
                continue;
            };
            let is_it = namespace == NAMESPACE && key == KEY;
            if is_it && !scheme(value).is_none_or(tell) {
                break;
            }
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::net::UnixStream;
        use std::sync::mpsc::{self, RecvTimeoutError};
        use std::time::Duration;
        use zbus::object_server::SignalEmitter;
        use zbus::zvariant::Value;

        /// Far longer than a portal takes.
        const BOUND: Duration = Duration::from_secs(10);

        /// A desktop's portal, which prefers dark.
        struct Portal;

        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl Portal {
            fn read_one(&self, namespace: &str, key: &str) -> zbus::fdo::Result<Value<'static>> {
                if (namespace, key) == (NAMESPACE, KEY) {
                    Ok(Value::U32(1))
                } else {
                    Err(zbus::fdo::Error::Failed("no such setting".to_owned()))
                }
            }

            #[zbus(signal)]
            async fn setting_changed(
                emitter: &SignalEmitter<'_>,
                namespace: &str,
                key: &str,
                value: Value<'_>,
            ) -> zbus::Result<()>;
        }

        #[test]
        fn the_scheme_is_told_as_it_is_and_as_it_changes_until_what_follows_it_is_dropped() {
            let (here, there) = UnixStream::pair().unwrap();
            let served = std::thread::spawn(move || {
                let builder = Builder::async_io_unix_stream(there).server(zbus::Guid::generate());
                let builder = builder.unwrap().p2p();
                let path = "/org/freedesktop/portal/desktop";
                builder.serve_at(path, Portal).unwrap().build().unwrap()
            });
            let following = Following::default();
            let (tell, told) = mpsc::channel();
            let builder = Builder::async_io_unix_stream(here).p2p();
            spawn(Some(builder), &following.0, move |it| tell.send(it).is_ok());
            let desktop = served.join().unwrap();
            assert_eq!(told.recv_timeout(BOUND), Ok(Scheme::Dark), "as it is");
            let change = |namespace: &str, key: &str, value: u32| {
                let body = (namespace, key, Value::U32(value));
                let path = "/org/freedesktop/portal/desktop";
                let interface = "org.freedesktop.portal.Settings";
                let none = None::<zbus::names::BusName<'_>>;
                desktop.emit_signal(none, path, interface, "SettingChanged", &body)
            };
            // Another setting's change says nothing of it: the next told is the scheme's own.
            change(NAMESPACE, "contrast", 1).unwrap();
            change("org.gnome.desktop.interface", KEY, 1).unwrap();
            for (value, expected) in [(2, Scheme::Light), (1, Scheme::Dark), (0, Scheme::Light)] {
                change(NAMESPACE, KEY, value).unwrap();
                assert_eq!(told.recv_timeout(BOUND), Ok(expected), "{value}");
            }
            drop(following);
            // Its thread ends, and what it told by is dropped with it.
            assert_eq!(
                told.recv_timeout(BOUND),
                Err(RecvTimeoutError::Disconnected)
            );
        }
    }
}
