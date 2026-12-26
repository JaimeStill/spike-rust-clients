//! Whether the service is there, and how long a read waits before it tries again.

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::task::Poll;
use std::time::{Duration, Instant};

use native_core::error::{Distrust, Error, Unlogged};
use native_core::events::{Reconnect, Step};
use native_core::problem::Problem;
use native_fixture::server::{Service, end, open_events, reply, respond, runtime, wait_for_close};
use native_http::client::{Client, TRUST_IS_READ_ONCE};
use native_http::presence::{LONGEST_ASKED, Rest};
use native_http::runtime::{Runtime, pause};

use crate::support::SOON;

/// Longer than any test runs.
const FOREVER: Duration = Duration::from_secs(3600);
/// Gives a request no answer.
const SILENT: u16 = 0;

/// A service that answers each request by the path's last part: `events` with a stream, and any other with that status.
fn by_path() -> Service {
    Service::handled(|request, stream| {
        let last = request.line.rsplit('/').next();
        match last.and_then(|it| it.parse().ok()) {
            None | Some(SILENT) => {}
            Some(status) => respond(stream, status, "{}"),
        }
    })
}

fn ask(runtime: &Runtime, client: &Client, status: u16) -> Result<(), Error> {
    runtime.block_on(client.get::<()>(&[&status.to_string()], &[]))
}

/// Whether the rest is over by now, or by a moment later.
fn is_over(runtime: &Runtime, client: &Client, rest: &mut Rest, within: Duration) -> bool {
    runtime.block_on(async {
        let mut over = pin!(client.is_over(rest));
        let mut late = pin!(pause(within));
        std::future::poll_fn(|context| {
            if over.as_mut().poll(context).is_ready() {
                return Poll::Ready(true);
            }
            late.as_mut().poll(context).map(|()| false)
        })
        .await
    })
}

const MOMENT: Duration = Duration::from_millis(60);

/// RFC 9110: 502, 503 and 504 say that nothing serves the request now. Any other answer is the service's own.
#[test]
fn the_first_answer_after_none_ends_a_rest_unless_a_gateway_gives_it() {
    let (service, runtime) = (by_path(), runtime());
    for (status, is_back) in [
        (200, true),
        (404, true),
        (409, true),
        (429, true),
        (500, true),
        (502, false),
        (503, false),
        (504, false),
        (SILENT, false),
    ] {
        let client = service.client();
        let lost = ask(&runtime, &client, SILENT).unwrap_err();
        let mut rest = client.rest(&lost, FOREVER, Duration::ZERO);
        assert!(!is_over(&runtime, &client, &mut rest, MOMENT), "{status}");
        // A clone's requests are this client's too.
        _ = ask(&runtime, &client.clone(), status);
        let wait = if is_back { SOON } else { MOMENT };
        let over = is_over(&runtime, &client, &mut rest, wait);
        assert_eq!(over, is_back, "{status}");
    }
}

#[test]
fn a_gateways_word_that_nothing_serves_counts_as_none() {
    let (service, runtime) = (by_path(), runtime());
    for status in [502, 503, 504] {
        let client = service.client();
        let lost = ask(&runtime, &client, status).unwrap_err();
        let mut rest = client.rest(&lost, FOREVER, Duration::ZERO);
        assert_eq!(ask(&runtime, &client, 200), Ok(()));
        assert!(is_over(&runtime, &client, &mut rest, SOON), "{status}");
    }
}

/// Or two reads of a service that answers and breaks off would wake each other for ever.
#[test]
fn an_answer_ends_no_rest_where_the_service_was_there_all_along() {
    let (service, runtime) = (by_path(), runtime());
    let client = service.client();
    let broke = Error::Network("it broke off".to_owned());
    assert_eq!(ask(&runtime, &client, 200), Ok(()));
    let mut rest = client.rest(&broke, FOREVER, Duration::ZERO);
    assert_eq!(ask(&runtime, &client, 200), Ok(()));
    assert!(!is_over(&runtime, &client, &mut rest, MOMENT));
}

#[test]
fn the_return_waits_for_the_least_of_a_rest_and_a_persons_word_does_not() {
    let (service, runtime) = (by_path(), runtime());
    let client = service.client();
    let least = Duration::from_millis(300);
    let lost = ask(&runtime, &client, SILENT).unwrap_err();
    let since = Instant::now();
    let mut rest = client.rest(&lost, FOREVER, least);
    assert_eq!(ask(&runtime, &client, 200), Ok(()));
    assert!(is_over(&runtime, &client, &mut rest, SOON));
    assert!(since.elapsed() >= least, "{:?}", since.elapsed());

    let mut rest = client.rest(&lost, FOREVER, FOREVER);
    // Also once the service is back, and its least still runs.
    _ = ask(&runtime, &client, SILENT);
    assert_eq!(ask(&runtime, &client, 200), Ok(()));
    assert!(!is_over(&runtime, &client, &mut rest, MOMENT));
    client.try_again();
    assert!(is_over(&runtime, &client, &mut rest, SOON));
    // One word is for the rests there were.
    let mut rest = client.rest(&lost, FOREVER, Duration::ZERO);
    assert!(!is_over(&runtime, &client, &mut rest, MOMENT));
}

fn refused(status: u16, header: &'static str) -> Problem {
    let service = Service::handled(move |_, stream| {
        reply(stream, status, &[("Retry-After", header)], b"");
    });
    match ask(&runtime(), &service.client(), status) {
        Err(Error::Refused(problem)) => problem,
        other => panic!("{other:?}"),
    }
}

#[test]
fn retry_after_is_read_in_seconds_and_what_is_none_is_left_aside() {
    let read = |header| refused(503, header).retry_after;
    assert_eq!(read("120"), Some(120));
    assert_eq!(read("0"), Some(0));
    for none in [
        "",
        "-1",
        "+5",
        "1.5",
        "soon",
        "Fri, 31 Dec 1999 23:59:59 GMT",
    ] {
        assert_eq!(read(none), None, "{none:?}");
    }
    assert_eq!(read("99999999999999999999999"), Some(u16::MAX));
    assert!(Duration::from_secs(u16::MAX.into()) > LONGEST_ASKED);
    // The longest that it is followed for: made from it, a rest has an end that a clock can hold.
    let service = by_path();
    let error = Error::Refused(refused(503, "99999999999999999999999"));
    _ = service.client().rest(&error, MOMENT, Duration::ZERO);
}

#[test]
fn a_read_waits_as_long_as_the_service_asks() {
    let (service, runtime) = (by_path(), runtime());
    let client = service.client();
    let error = Error::Refused(refused(503, "1"));
    let since = Instant::now();
    let mut rest = client.rest(&error, Duration::from_millis(1), Duration::ZERO);
    assert!(is_over(&runtime, &client, &mut rest, SOON));
    assert!(since.elapsed() >= Duration::from_secs(1));
}

/// An answer to another request says nothing of the one it was asked for.
#[test]
fn what_the_service_asked_for_stands_until_a_person_asks() {
    let (service, runtime) = (by_path(), runtime());
    for status in [503, 429, 500] {
        let client = service.client();
        let error = Error::Refused(refused(status, "3600"));
        let mut rest = client.rest(&error, Duration::ZERO, Duration::ZERO);
        _ = ask(&runtime, &client, SILENT);
        assert_eq!(ask(&runtime, &client, 200), Ok(()));
        assert!(!is_over(&runtime, &client, &mut rest, MOMENT), "{status}");
        client.try_again();
        assert!(is_over(&runtime, &client, &mut rest, SOON), "{status}");
    }
}

fn slow(attempts: u32, delay: Duration) -> Reconnect {
    Reconnect {
        attempts,
        delay,
        longest_delay: FOREVER,
    }
}

/// Answers `/events` as the status that is held says, with a stream at 200, and all else with `null`.
fn with_events(status: &Arc<AtomicU16>, stays: bool) -> Service {
    let status = Arc::clone(status);
    Service::handled(move |request, stream| {
        let status = status.load(Ordering::SeqCst);
        match (status, request.line.ends_with("/events")) {
            (SILENT, _) => {}
            (200, true) => {
                open_events(stream);
                if stays {
                    wait_for_close(stream);
                } else {
                    end(stream);
                }
            }
            (200, false) => respond(stream, 200, "null"),
            (status, _) => respond(stream, status, "{}"),
        }
    })
}

#[test]
fn a_stream_says_once_that_it_cannot_be_opened_until_it_is() {
    let status = Arc::new(AtomicU16::new(503));
    let (service, runtime) = (with_events(&status, true), runtime());
    let reconnect = slow(u32::MAX, Duration::from_millis(1));
    let client = service.client();
    let mut follow = client.follow(&["events"], &[], None, reconnect).unwrap();
    assert_eq!(runtime.block_on(follow.step()), Ok(Step::Reconnecting));
    // The service counts the tries that are told of no more, and then lets one in.
    let step = runtime.block_on(async {
        let mut step = pin!(follow.step());
        let mut arrived = 0;
        while arrived < 5 {
            let mut late = pin!(pause(Duration::from_millis(1)));
            std::future::poll_fn(|context| {
                assert!(step.as_mut().poll(context).is_pending(), "told again");
                late.as_mut().poll(context)
            })
            .await;
            arrived += service.arrived().len();
        }
        status.store(200, Ordering::SeqCst);
        step.await
    });
    assert_eq!(step, Ok(Step::Opened));
}

/// Its own wait is an hour, so nothing but the return opens it.
#[test]
fn a_stream_that_was_given_up_on_opens_as_soon_as_another_request_is_answered() {
    let status = Arc::new(AtomicU16::new(404));
    let (service, runtime) = (with_events(&status, true), runtime());
    let client = service.client();
    let reconnect = slow(40, Duration::from_millis(1));
    let mut follow = client.follow(&["events"], &[], None, reconnect).unwrap();
    let step = runtime.block_on(follow.step());
    assert!(matches!(step, Err(Error::Refused(_))), "{step:?}");
    for now in [SILENT, 200] {
        status.store(now, Ordering::SeqCst);
        _ = runtime.block_on(client.get::<()>(&["any"], &[]));
    }
    let step = runtime.block_on(async {
        let mut step = pin!(follow.step());
        let mut late = pin!(pause(SOON));
        std::future::poll_fn(|context| match step.as_mut().poll(context) {
            Poll::Ready(step) => Poll::Ready(Some(step)),
            Poll::Pending => late.as_mut().poll(context).map(|()| None),
        })
        .await
    });
    assert_eq!(step, Some(Ok(Step::Opened)));
}

#[test]
fn a_service_that_asks_for_longer_than_the_longest_wait_is_lost_at_once() {
    let service = Service::handled(|_, stream| {
        reply(stream, 503, &[("Retry-After", "2")], b"");
    });
    let reconnect = Reconnect {
        attempts: 5,
        delay: Duration::from_millis(1),
        longest_delay: Duration::from_secs(1),
    };
    let client = service.client();
    let mut follow = client.follow(&["events"], &[], None, reconnect).unwrap();
    let step = runtime().block_on(follow.step());
    assert!(matches!(step, Err(Error::Refused(_))), "{step:?}");
    assert_eq!(service.arrived().len(), 1);
}

/// The limit that is stated: whatever wakes them, each read tries at most once in its first wait.
#[test]
fn many_reads_of_a_service_that_comes_and_goes_stay_within_their_limit() {
    const READS: usize = 20;
    /// By their own waits, which double, this many tries take each read 127 delays.
    const TRIES: usize = READS * 8;
    let delay = Duration::from_millis(100);
    let status = Arc::new(AtomicU16::new(200));
    let (service, runtime) = (with_events(&status, false), runtime());
    let client = service.client();
    let since = Instant::now();
    let tasks: Vec<_> = (0..READS)
        .map(|_| {
            let reconnect = slow(u32::MAX, delay);
            let mut follow = client.follow(&["events"], &[], None, reconnect).unwrap();
            runtime.spawn(async move {
                loop {
                    _ = follow.step().await;
                }
            })
        })
        .collect();
    // The time is taken after the count, so that a slow machine only widens the limit.
    let mut tried = 0;
    let whole = loop {
        for now in [SILENT, 200] {
            status.store(now, Ordering::SeqCst);
            _ = runtime.block_on(client.get::<()>(&["any"], &[]));
        }
        let arrived = service.arrived();
        let tries = arrived.iter().filter(|it| it.line.ends_with("/events"));
        tried += tries.count();
        let whole = since.elapsed().as_millis() / delay.as_millis() + 1;
        assert!(tried as u128 <= READS as u128 * whole, "{tried} in {whole}");
        if tried >= TRIES {
            break whole;
        }
    };
    drop(tasks);
    // So the return did wake them.
    assert!(whole < 127, "{tried} in {whole}");
}

/// An authority added since counts for the next client alone where trust is read once. A person's word, or an answer to
/// something else, still ends the rest: the service may show another certificate by then.
#[test]
fn no_clock_ends_a_rest_where_only_a_new_start_has_the_authority_trusted() {
    let (service, runtime) = (by_path(), runtime());
    let client = service.client();
    let refused = |why| Error::Untrusted {
        why,
        detail: Unlogged(String::new()),
    };
    let rest = |why| client.rest(&refused(why), Duration::from_millis(1), Duration::ZERO);

    let mut expired = rest(Distrust::Expired);
    assert!(is_over(&runtime, &client, &mut expired, SOON));

    let mut unknown = rest(Distrust::UnknownAuthority);
    let within = if TRUST_IS_READ_ONCE { MOMENT } else { SOON };
    let over = is_over(&runtime, &client, &mut unknown, within);
    assert_eq!(over, !TRUST_IS_READ_ONCE);

    let mut unknown = rest(Distrust::UnknownAuthority);
    client.try_again();
    assert!(is_over(&runtime, &client, &mut unknown, SOON));

    _ = ask(&runtime, &client, SILENT);
    let mut unknown = rest(Distrust::UnknownAuthority);
    ask(&runtime, &client, 200).unwrap();
    assert!(is_over(&runtime, &client, &mut unknown, SOON));
}
