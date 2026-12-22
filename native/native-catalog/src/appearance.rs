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
    portal::spawn(None, portal::READ_TIME, &following.0, tell);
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
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;
    use zbus::blocking::connection::Builder;
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedValue, Value};

    const NAMESPACE: &str = "org.freedesktop.appearance";
    const KEY: &str = "color-scheme";

    /// How long each call on the bus may take, the first read among them: what D-Bus's own library gives a call. That
    /// read may be what starts the portal, which takes seconds as a desktop comes up, and nothing waits for it but
    /// the changes told in the meantime, which are kept and told after it.
    pub(super) const READ_TIME: Duration = Duration::from_secs(25);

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
        let value = match Value::from(value) {
            // As `Read` answers, inside one layer more.
            Value::Value(inner) => u32::try_from(*inner).ok()?,
            value => u32::try_from(value).ok()?,
        };
        Some(match value {
            1 => Scheme::Dark,
            2 => Scheme::Light,
            _ => Scheme::default(),
        })
    }

    /// The scheme as it is now, by `ReadOne`, or by `Read`, its elder, from a portal of the interface's first version.
    fn read(settings: &Proxy<'_>) -> zbus::Result<OwnedValue> {
        match settings.call("ReadOne", &(NAMESPACE, KEY)) {
            Err(zbus::Error::MethodError(name, ..))
                if name == "org.freedesktop.DBus.Error.UnknownMethod" =>
            {
                settings.call("Read", &(NAMESPACE, KEY))
            }
            said => said,
        }
    }

    /// Follows on a thread, over `builder`'s connection, or the session bus's, each call on it within `limit`.
    pub(super) fn spawn(
        builder: Option<Builder<'static>>,
        limit: Duration,
        kept: &Kept,
        tell: impl Fn(Scheme) -> bool + Send + 'static,
    ) {
        let kept = Arc::clone(kept);
        // Without a thread, the scheme stays as the program starts with it.
        _ = std::thread::Builder::new()
            .name("scheme".to_owned())
            .spawn(move || _ = follow(builder, limit, &kept, &tell));
    }

    fn follow(
        builder: Option<Builder<'static>>,
        limit: Duration,
        kept: &Kept,
        tell: &impl Fn(Scheme) -> bool,
    ) -> zbus::Result<()> {
        let builder = builder.map_or_else(Builder::session, Ok)?;
        // zbus has no limit for connecting, only for the calls after it: a bus that takes the connection and never
        // authenticates it holds this thread until the program ends. Nothing waits for it, and dropping what follows
        // doesn't either.
        let connection = builder.method_timeout(limit).build()?;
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
        // A portal that fails to say it now, or not in time, may still say when it changes.
        let now = read(&settings).ok().and_then(scheme);
        if !now.is_none_or(tell) {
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
        use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
        use zbus::object_server::{Interface, SignalEmitter};

        /// Far longer than a portal takes.
        const BOUND: Duration = Duration::from_secs(10);
        const PATH: &str = "/org/freedesktop/portal/desktop";

        /// How a portal answers what it is asked.
        #[derive(Clone, Copy)]
        enum Answers {
            AtOnce,
            After(Duration),
            Never,
        }

        /// A desktop's portal, which prefers dark, and says when it is asked.
        struct Portal(Answers, Sender<()>);

        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl Portal {
            async fn read_one(
                &self,
                namespace: &str,
                key: &str,
            ) -> zbus::fdo::Result<Value<'static>> {
                _ = self.1.send(());
                match self.0 {
                    Answers::AtOnce => {}
                    Answers::After(time) => std::thread::sleep(time),
                    Answers::Never => std::future::pending().await,
                }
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

        /// A portal of the interface's first version, which has no `ReadOne`, and wraps what `Read` answers twice.
        struct Elder;

        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl Elder {
            fn read(&self, _namespace: &str, _key: &str) -> Value<'static> {
                Value::Value(Box::new(Value::U32(1)))
            }
        }

        /// A portal's own end, what follows it, and what that tells.
        struct Desktop(Connection, Following, Receiver<Scheme>);

        impl Desktop {
            /// Follows a portal with each call on it within `limit`.
            fn new(portal: impl Interface, limit: Duration) -> Self {
                let (here, there) = UnixStream::pair().unwrap();
                let served = std::thread::spawn(move || {
                    let builder =
                        Builder::async_io_unix_stream(there).server(zbus::Guid::generate());
                    let builder = builder.unwrap().p2p();
                    builder.serve_at(PATH, portal).unwrap().build().unwrap()
                });
                let following = Following::default();
                let (tell, told) = mpsc::channel();
                let builder = Builder::async_io_unix_stream(here).p2p();
                let tell = move |it| tell.send(it).is_ok();
                spawn(Some(builder), limit, &following.0, tell);
                Self(served.join().unwrap(), following, told)
            }

            fn change(&self, namespace: &str, key: &str, value: u32) {
                let body = (namespace, key, Value::U32(value));
                let interface = "org.freedesktop.portal.Settings";
                let none = None::<zbus::names::BusName<'_>>;
                let sent = self
                    .0
                    .emit_signal(none, PATH, interface, "SettingChanged", &body);
                sent.unwrap();
            }

            fn told(&self) -> Result<Scheme, RecvTimeoutError> {
                self.2.recv_timeout(BOUND)
            }
        }

        #[test]
        fn the_scheme_is_told_as_it_is_and_as_it_changes_until_what_follows_it_is_dropped() {
            let mut desktop = Desktop::new(Portal(Answers::AtOnce, mpsc::channel().0), READ_TIME);
            assert_eq!(desktop.told(), Ok(Scheme::Dark), "as it is");
            // Another setting's change says nothing of it: the next told is the scheme's own.
            desktop.change(NAMESPACE, "contrast", 1);
            desktop.change("org.gnome.desktop.interface", KEY, 1);
            for (value, expected) in [(2, Scheme::Light), (1, Scheme::Dark), (0, Scheme::Light)] {
                desktop.change(NAMESPACE, KEY, value);
                assert_eq!(desktop.told(), Ok(expected), "{value}");
            }
            drop(std::mem::take(&mut desktop.1));
            // Its thread ends, and what it told by is dropped with it.
            assert_eq!(desktop.told(), Err(RecvTimeoutError::Disconnected));
        }

        #[test]
        fn a_portal_that_never_says_what_the_scheme_is_is_still_heard_when_it_changes() {
            let (asked, was_asked) = mpsc::channel();
            let limit = Duration::from_millis(50);
            let desktop = Desktop::new(Portal(Answers::Never, asked), limit);
            // It listens before it asks, so what comes from here on is heard.
            was_asked.recv_timeout(BOUND).unwrap();
            for (value, expected) in [(1, Scheme::Dark), (2, Scheme::Light)] {
                desktop.change(NAMESPACE, KEY, value);
                assert_eq!(desktop.told(), Ok(expected), "{value}");
            }
        }

        #[test]
        fn a_portal_slower_than_a_window_waits_for_is_told_when_it_answers() {
            let slow = Answers::After(crate::PORTAL_TIME + Duration::from_millis(100));
            let desktop = Desktop::new(Portal(slow, mpsc::channel().0), READ_TIME);
            assert_eq!(desktop.told(), Ok(Scheme::Dark));
        }

        #[test]
        fn a_portal_of_the_first_version_is_read_by_what_it_has() {
            let desktop = Desktop::new(Elder, READ_TIME);
            assert_eq!(desktop.told(), Ok(Scheme::Dark));
            desktop.change(NAMESPACE, KEY, 2);
            assert_eq!(desktop.told(), Ok(Scheme::Light));
        }
    }
}
