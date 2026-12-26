//! TLS: a certificate that the system refuses, against a service on loopback. What it accepts, and every other reason to
//! refuse, is tested where the whole client reads through it: `trust` in `mikoshi-domain`.

use std::time::Duration;

use native_core::error::{Distrust, Error};
use native_core::events::Reconnect;
use native_core::request::Access;
use native_fixture::server::{Service, runtime};
use native_fixture::tls::{Authority, Relay, Valid};
use native_http::client::{Client, Options};
use native_http::runtime::pause;

/// Longer than any test runs.
const FOREVER: Duration = Duration::from_secs(3600);

fn before(service: &Service, authority: &Authority) -> (Relay, Client) {
    let relay = Relay::new(service.address(), authority.sign("127.0.0.1", Valid::Now));
    let url = relay.url("127.0.0.1");
    let client = Client::new(&url, Access::ReadOnly, Options::default());
    (relay, client.unwrap())
}

#[test]
fn a_service_nobody_vouches_for_is_refused_before_it_is_asked_anything() {
    let service = Service::answering([(200, "7")]);
    let authority = Authority::new();
    let (relay, client) = before(&service, &authority);
    let runtime = runtime();
    // Some services show their authority's own certificate too, for which macOS has another code.
    for shown in [None, Some(authority.sign_with_own("127.0.0.1"))] {
        if let Some(shown) = shown {
            relay.show(shown);
        }
        let error = runtime.block_on(client.get::<u32>(&["x"], &[]));
        let error = error.unwrap_err();
        let Error::Untrusted { why, .. } = &error else {
            panic!("{error:?}");
        };
        assert_eq!(*why, Distrust::UnknownAuthority, "{error:?}");
        assert_eq!(relay.was_sent(), 0);
        let logged = error.in_log().to_string();
        assert!(!logged.contains("127.0.0.1"), "{logged}");
        assert!(!format!("{error:?}").contains("invalid peer"), "{error:?}");
    }
    assert!(service.is_done());
}

/// It isn't a break, which is tried again soon and told only after some tries.
#[test]
fn a_stream_tells_of_a_refused_certificate_at_once_and_rests_long_before_it_tries_again() {
    let service = Service::answering([(200, "7")]);
    let authority = Authority::new();
    let (relay, client) = before(&service, &authority);
    let reconnect = Reconnect {
        attempts: 40,
        delay: Duration::from_millis(1),
        longest_delay: FOREVER,
    };
    let mut follow = client.follow(&["x"], &[], None, reconnect).unwrap();
    runtime().block_on(async {
        let told = follow.step().await;
        assert!(matches!(told, Err(Error::Untrusted { .. })), "{told:?}");
        // The rest is hours long, so what comes first is the pause.
        let next = follow.step();
        futures_util::pin_mut!(next);
        let waited =
            futures_util::future::select(next, Box::pin(pause(Duration::from_millis(100))));
        assert!(matches!(
            waited.await,
            futures_util::future::Either::Right(_)
        ));
    });
    assert_eq!(relay.was_sent(), 0);
}
