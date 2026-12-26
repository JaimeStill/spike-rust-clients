//! A service whose certificate an authority of its own signed, as in a private network: read where the system trusts that
//! authority, and refused in words a person can act on where it doesn't, or where the certificate itself is wrong.
//!
//! The authority is made anew by each test, for `localhost`. No test changes what this machine trusts: on Linux one runs
//! itself again as a process that names a store of its own, and the one that has the system trust the authority, on all
//! three desktops, runs on a runner of GitHub's alone ([`store`]), by `scripts/check/trust.sh`.

mod store;

use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use mikoshi_domain::contexts::Contexts;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Events, Feed, Heard};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::items::Items;
use mikoshi_fixture::chat::{SESSION, turn_happened};
use mikoshi_fixture::server::{SOON, open_events, resumable};
use mikoshi_fixture::store::Store;
use mikoshi_fixture::tls::{Authority, Relay, Valid};
use native_core::error::{Distrust, Error as ServiceError};
use native_core::events::Reconnect;
use native_core::page::PageRequest;
use native_core::request::Access;
use native_http::client::{Client, Options, TRUST_IS_READ_ONCE};
use native_http::runtime::Runtime;

use crate::support::{Service, pdf, runtime};

const HOST: &str = "localhost";
/// Longer than any test runs.
const FOREVER: Duration = Duration::from_secs(3600);

/// A service behind a relay that shows a certificate of `authority`'s.
struct Private {
    authority: Authority,
    relay: Relay,
    service: Service,
    /// Has the stream that is open tell of one more event.
    tell: Sender<()>,
    runtime: Runtime,
}

fn reader(relay: &Relay) -> Client {
    Client::new(&relay.url(HOST), Access::ReadOnly, Options::default()).unwrap()
}

impl Private {
    fn new(authority: Authority) -> Self {
        let (tell, told) = channel();
        let told = Mutex::new(told);
        let service = Store::usual().serve(move |request, stream| {
            let is_events = request.line.contains("/api/events");
            if is_events {
                open_events(stream);
                let told = told.lock().unwrap();
                for number in 1..=2 {
                    if told.recv_timeout(SOON).is_err() {
                        break;
                    }
                    let id = number.to_string();
                    resumable(stream, &id, &turn_happened(&id, SESSION));
                }
            }
            is_events
        });
        let relay = Relay::new(service.address(), authority.sign(HOST, Valid::Now));
        Self {
            authority,
            relay,
            service,
            tell,
            runtime: runtime(),
        }
    }

    fn client(&self) -> Client {
        reader(&self.relay)
    }

    fn feed(&self, client: &Client) -> Feed {
        let reconnect = Reconnect {
            attempts: 1,
            delay: FOREVER,
            longest_delay: FOREVER,
        };
        Events::new(client.clone()).feed(reconnect).unwrap()
    }

    /// Reads the tree and an item, as a person does who opens the client.
    fn reads(&self, client: &Client) {
        let (contexts, page) = (Contexts::new(client.clone()), PageRequest::default());
        let children = contexts.children(ContextId::ROOT, &page);
        let children = self.runtime.block_on(children).unwrap();
        assert_eq!(children.items.len(), 1);
        let items = Items::new(client.clone());
        let item = self.runtime.block_on(items.find(pdf())).unwrap();
        assert_eq!(item.item.name, "a.pdf");
    }

    /// The error of a read by `client`, which sent nothing after its handshake. Nobody has read through `relay` before.
    fn refusal_of(&self, relay: &Relay, client: &Client) -> (Distrust, Error) {
        _ = self.service.arrived();
        let contexts = Contexts::new(client.clone());
        let found = self.runtime.block_on(contexts.find(ContextId::ROOT));
        let error = found.unwrap_err();
        let Error::Service(ServiceError::Untrusted { why, .. }) = &error else {
            panic!("{error:?}");
        };
        // What each system says is evidence of the run.
        println!("{why:?}: {error}\n  Why: {}", error.technical().unwrap());
        assert_eq!(relay.was_sent(), 0);
        assert!(self.service.is_done());
        (*why, error)
    }

    /// A client of a system that trusts the authority reads all it reads elsewhere, and refuses a certificate that is
    /// wrong all the same.
    fn is_read_and_what_is_wrong_is_refused(&self) {
        let client = self.client();
        self.reads(&client);

        // One stream tells of two events, the second after the first was read.
        let mut feed = self.feed(&client);
        let mut hear = || self.runtime.block_on(feed.next());
        assert_eq!(hear(), Heard::Connected { missed: true });
        for number in ["1", "2"] {
            self.tell.send(()).unwrap();
            let heard = hear();
            let Heard::Event(Ok(event)) = &heard else {
                panic!("{heard:?}");
            };
            assert_eq!(event.id, number);
        }
        let asked = self.service.arrived();
        let streams = asked.iter().filter(|it| it.line.contains("/api/events"));
        assert_eq!(streams.count(), 1);
        assert!(asked.iter().all(|it| it.line.starts_with("GET ")));

        let (over, early) = if cfg!(any(windows, target_vendor = "apple")) {
            (Distrust::OutOfDate, Distrust::OutOfDate)
        } else {
            (Distrust::Expired, Distrust::NotYetValid)
        };
        for (shown, why) in [
            (
                self.authority.sign("mikoshi.test", Valid::Now),
                Distrust::WrongName,
            ),
            (self.authority.sign(HOST, Valid::Before), over),
            (self.authority.sign(HOST, Valid::Later), early),
        ] {
            let relay = Relay::new(self.service.address(), shown);
            assert_eq!(self.refusal_of(&relay, &reader(&relay)).0, why);
        }
    }

    /// Once the certificate is renewed, the client that was refused reads again, and its stream tries as soon as a person
    /// asks for it.
    fn comes_back_once_the_certificate_is_renewed(&self) {
        let late = Relay::new(
            self.service.address(),
            self.authority.sign(HOST, Valid::Before),
        );
        let client = reader(&late);
        let mut feed = self.feed(&client);
        let heard = self.runtime.block_on(feed.next());
        assert!(
            matches!(&heard, Heard::Lost(error) if error.is_untrusted()),
            "{heard:?}"
        );
        late.show(self.authority.sign(HOST, Valid::Now));
        client.try_again();
        let heard = self.runtime.block_on(feed.next());
        assert_eq!(heard, Heard::Connected { missed: true });
        self.reads(&client);
    }

    /// Another authority answers for the service a while, as a hotel's page or a proxy does. The stream is there again by
    /// itself afterwards, with nobody asking for it. Tried where a process may name its own trust store.
    #[cfg(target_os = "linux")]
    fn comes_back_by_itself_once_nobody_else_answers(&self) {
        use std::future::{Future, poll_fn};
        use std::pin::pin;

        use native_http::runtime::pause;

        let relay = Relay::new(
            self.service.address(),
            Authority::new().sign(HOST, Valid::Now),
        );
        let soon = Duration::from_millis(50);
        let reconnect = Reconnect {
            attempts: 1,
            delay: soon,
            longest_delay: soon,
        };
        let mut feed = Events::new(reader(&relay)).feed(reconnect).unwrap();
        let mut hear = || {
            self.runtime.block_on(async {
                let (mut next, mut late) = (pin!(feed.next()), pin!(pause(SOON)));
                poll_fn(|context| {
                    assert!(late.as_mut().poll(context).is_pending(), "no try came");
                    next.as_mut().poll(context)
                })
                .await
            })
        };
        for _ in 0..2 {
            let heard = hear();
            assert!(
                matches!(&heard, Heard::Lost(error) if error.is_untrusted()),
                "{heard:?}"
            );
        }
        relay.show(self.authority.sign(HOST, Valid::Now));
        // One more try may have begun before that.
        let heard = match hear() {
            Heard::Lost(_) => hear(),
            heard => heard,
        };
        assert_eq!(heard, Heard::Connected { missed: true });
    }
}

#[test]
fn an_authority_that_the_system_does_not_trust_is_refused_and_nothing_is_asked() {
    let private = Private::new(Authority::new());
    let (why, error) = private.refusal_of(&private.relay, &private.client());
    assert_eq!(why, Distrust::UnknownAuthority);
    let told = error.to_string();
    let again = told.contains("start this client again");
    assert_eq!(again, cfg!(target_os = "linux"), "{told}");
}

/// Only Linux lets a process name its own trust store, by the variables that OpenSSL reads. This test runs itself again as
/// a child that names a file which the child itself writes.
#[cfg(target_os = "linux")]
#[test]
fn an_authority_in_the_store_of_this_process_is_trusted_and_a_wrong_certificate_still_refused() {
    use std::path::PathBuf;
    use std::process::Command;

    const CHILD: &str = "MIKOSHI_TEST_TRUST_CHILD";
    const FILE: &str = "SSL_CERT_FILE";
    if std::env::var_os(CHILD).is_some() {
        let authority = Authority::new();
        std::fs::write(std::env::var_os(FILE).unwrap(), authority.pem()).unwrap();
        let private = Private::new(authority);
        private.is_read_and_what_is_wrong_is_refused();
        private.comes_back_once_the_certificate_is_renewed();
        private.comes_back_by_itself_once_nobody_else_answers();
        return;
    }
    let file = format!("trust-{}.pem", std::process::id());
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(file);
    let name = "trust::an_authority_in_the_store_of_this_process_is_trusted_and_a_wrong_certificate_still_refused";
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(CHILD, "1")
        .env(FILE, &file)
        .env_remove("SSL_CERT_DIR")
        .output()
        .unwrap();
    _ = std::fs::remove_file(&file);
    let said = String::from_utf8_lossy(&child.stdout);
    let failed = String::from_utf8_lossy(&child.stderr);
    println!("{said}");
    assert!(child.status.success(), "{said}{failed}");
    // The child ran this test, and not none, as a name that no longer matches it would.
    assert!(said.contains(" 1 passed"), "{said}");
}

#[test]
#[ignore = "it changes what the system trusts, so it runs on a runner alone, by scripts/check/trust.sh"]
fn an_authority_that_the_system_comes_to_trust_is_read_until_it_is_taken_out_again() {
    store::is_a_runners();
    let private = Private::new(Authority::new());
    // Each has a relay of its own, which counts what it alone was sent.
    let show = || {
        Relay::new(
            private.service.address(),
            private.authority.sign(HOST, Valid::Now),
        )
    };
    let first = show();
    let before = reader(&first);
    let refused = private.refusal_of(&first, &before).0;
    assert_eq!(refused, Distrust::UnknownAuthority);

    let trusted = store::Trusted::add(&private.authority);
    private.is_read_and_what_is_wrong_is_refused();
    private.comes_back_once_the_certificate_is_renewed();
    // A client that was there before is why a person is told to start it again on Linux, and only there.
    if TRUST_IS_READ_ONCE {
        let refused = private.refusal_of(&first, &before).0;
        assert_eq!(refused, Distrust::UnknownAuthority);
    } else {
        private.reads(&before);
    }

    drop(trusted);
    let last = show();
    let refused = private.refusal_of(&last, &reader(&last)).0;
    assert_eq!(refused, Distrust::UnknownAuthority);
}
