//! A file comes into a context once, whatever breaks, and says where it stands.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::support::SHARE;
use crate::support::uploads::{Case, TEXT};
use mikoshi_domain::uploads::{Cancelled, Doing, Now, Order, Reached, Sent};
use mikoshi_fixture::answers::problem;
use mikoshi_fixture::server::respond;
use mikoshi_fixture::store::Store;
use mikoshi_fixture::uploads::{Fault, Uploads as Fakes};
use native_http::upload::Ticket;

#[test]
fn a_file_is_sent_and_placed() {
    let case = Case::new("placed", Store::new(4, |it| it));
    let (placed, told) = case.send(&case.order);
    let placed = placed.unwrap();
    assert!(!placed.was_there);
    let [held] = &case.store.items()[..] else {
        panic!("{:?}", case.store.items());
    };
    assert_eq!(held.id, placed.item.to_string());
    assert_eq!((&*held.name, &*held.media_type), ("tape.txt", "text/plain"));
    assert_eq!(
        (&*held.bytes, &held.contexts[..]),
        (TEXT, &[SHARE.to_owned()][..])
    );
    assert!(told.iter().all(|now| now.length == TEXT.len() as u64));
    assert_eq!(told.last().unwrap().doing, Doing::Placing);
    let order = |now: &Now| match now.reached {
        Reached::Nothing => 0,
        Reached::Sending(_) => 1,
        Reached::Sent(_) => 2,
        Reached::Arrived(_) => 3,
    };
    assert!(told.iter().map(order).is_sorted(), "{told:?}");
    // What the service keeps is never more than what it has or is on its way, and is all of it in the end.
    let kept = |now: &Now| match now.doing {
        Doing::Sending(sent) => now.kept.is_some_and(|kept| kept <= sent),
        _ => true,
    };
    assert!(told.iter().all(kept), "{told:?}");
    let is_behind = |now: &Now| matches!(now.doing, Doing::Sending(sent) if now.kept < Some(sent));
    assert!(told.iter().any(is_behind), "{told:?}");
    assert_eq!(told.last().unwrap().kept, Some(TEXT.len() as u64));
}

/// The service takes the file, whatever became of the context meanwhile, which only the placing finds out. An item that is
/// gone is refused in the same way, and is another trouble.
#[test]
fn a_file_whose_context_is_gone_is_an_item_in_none() {
    let case = Case::new("homeless", Store::new(100, |it| it));
    case.store.contexts.remove(SHARE);
    let sent = case.send_noting(&case.order).0;
    let [held] = &case.store.items()[..] else {
        panic!("{:?}", case.store.items());
    };
    assert_eq!(sent, Ok(Sent::Homeless(held.id.parse().unwrap())));
    assert!(held.contexts.is_empty());

    let case = Case::new("itemless", Store::new(100, |it| it));
    let order = Order {
        reached: Reached::Arrived(held.id.parse().unwrap()),
        ..case.order.clone()
    };
    let error = case.send(&order).0.unwrap_err();
    assert!(error.is_gone(), "{error}");
}

#[test]
fn a_file_that_is_there_already_says_so_and_is_not_placed_again() {
    let store = Store::new(100, |it| it);
    store.add("tape.txt", "text/plain", TEXT, &[SHARE]);
    let case = Case::new("there", store);
    let placed = case.send(&case.order).0.unwrap();
    assert!(placed.was_there);
    assert_eq!(case.store.items().len(), 1);
    assert!(!case.lines().iter().any(|line| line.starts_with("PUT")));
}

/// The service finished, and its answer was lost. It has forgotten the upload, and only its items tell.
#[test]
fn a_lost_answer_to_the_last_piece_finds_the_item() {
    let store = Store::new(100, |it| it.fails("PATCH", 1, Fault::Unanswered));
    let other = store.add("other.txt", "text/plain", TEXT, &[]);
    let case = Case::new("lost", store);
    let placed = case.send(&case.order).0.unwrap();
    assert_ne!(placed.item.to_string(), other.id, "its name is another");
    assert_eq!(case.store.items().len(), 2, "it was sent once");
    assert_eq!(case.store.items()[1].contexts, [SHARE]);
}

/// It stops with what is known by then: that all of it was sent, for as long as the service doesn't say what it holds, and
/// that the service lacks some of it, once that refused the last piece.
#[test]
fn a_failure_after_all_of_it_was_sent_says_so_until_the_service_answers() {
    let lost = |it: Fakes| {
        let it = it.fails("PATCH", 1, Fault::Unanswered);
        (1..=3).fold(it, |it, nth| it.fails("HEAD", nth, Fault::Refused(403)))
    };
    let case = Case::new("sent", Store::new(100, lost));
    let (failed, told) = case.send(&case.order);
    assert!(failed.is_err());
    let order = case.reached(&told);
    assert!(matches!(order.reached, Reached::Sent(_)), "{order:?}");
    assert_eq!(case.store.items().len(), 1, "it did arrive");
    let (failed, told) = case.send(&order);
    assert!(failed.is_err());
    let order = case.reached(&told);
    assert!(matches!(order.reached, Reached::Sent(_)), "{order:?}");
    assert!(case.send(&order).0.is_err());
    assert!(case.send(&order).0.is_ok());
    assert_eq!(case.store.items().len(), 1, "once");

    for status in [400, 403, 422] {
        let refused = Store::new(100, |it| it.fails("PATCH", 1, Fault::Refused(status)));
        let case = Case::new("refused-whole", refused);
        let (failed, told) = case.send(&case.order);
        assert!(failed.is_err());
        let order = case.reached(&told);
        assert!(matches!(order.reached, Reached::Sending(_)), "{order:?}");
    }
}

#[test]
fn an_upload_the_service_forgot_begins_anew() {
    let store = Store::new(4, |it| it.fails("PATCH", 3, Fault::Forgotten));
    let case = Case::new("forgotten", store);
    assert!(case.send(&case.order).0.is_ok());
    let posts = case.lines().into_iter().filter(|it| it.starts_with("POST"));
    assert_eq!(posts.count(), 2);
    assert_eq!(case.store.items()[0].bytes, TEXT);
}

#[test]
fn an_upload_that_is_always_forgotten_is_given_up() {
    let store = Store::new(4, |it| {
        (1..=9).fold(it, |it, nth| it.fails("PATCH", nth, Fault::Forgotten))
    });
    let case = Case::new("forgotten-always", store);
    assert!(case.send(&case.order).0.is_err());
    let posts = case.lines().into_iter().filter(|it| it.starts_with("POST"));
    assert_eq!(posts.count(), 2);
}

/// What was last told is written down and read again, as a restart does, at every step there is.
#[test]
fn an_order_goes_on_from_every_step_it_told_of() {
    let case = Case::new("steps", Store::new(4, |it| it));
    let (_, told) = case.send(&case.order);
    let mut steps: Vec<Reached> = told.into_iter().map(|now| now.reached).collect();
    steps.dedup();
    assert_eq!(steps.len(), 4);
    for reached in steps {
        let mut order = case.order.clone();
        order.reached = reached;
        let json = serde_json::to_string(&order).unwrap();
        let has_arrived = matches!(order.reached, Reached::Arrived(_));
        let again = case.send(&serde_json::from_str(&json).unwrap()).0.unwrap();
        assert_eq!(
            again.was_there, !has_arrived,
            "it may have placed it itself"
        );
        assert_eq!(again.item.to_string(), case.store.items()[0].id);
        assert_eq!(case.store.items().len(), 1);
        assert_eq!(case.store.items()[0].contexts, [SHARE]);
    }
}

#[test]
fn placing_is_tried_again_after_what_may_pass_and_not_after_a_refusal() {
    for (status, tries) in [(503, 3), (409, 1)] {
        let store = Store::new(100, |it| it);
        let count = AtomicUsize::new(0);
        let service = store.serve(move |request, stream| {
            let is_placing = request.line.starts_with("PUT");
            if is_placing && count.fetch_add(1, Ordering::SeqCst) < 2 {
                let (status, body) = problem(status, "no", "");
                respond(stream, status, &body);
                return true;
            }
            false
        });
        let case = Case::over("placing", store, service);
        let (placed, told) = case.send(&case.order);
        assert_eq!(placed.is_ok(), status == 503, "{placed:?}");
        let puts = case.lines().into_iter().filter(|it| it.starts_with("PUT"));
        assert_eq!(puts.count(), tries);
        assert!(matches!(told.last().unwrap().reached, Reached::Arrived(_)));
    }
}

#[test]
fn a_cancelled_order_leaves_nothing_or_says_what_is_left() {
    let case = Case::new(
        "cancelled",
        Store::new(4, |it| it.fails("PATCH", 2, Fault::Refused(403))),
    );
    assert_eq!(case.cancel(&case.order), Ok(Cancelled::Stopped));
    let (failed, told) = case.send(&case.order);
    assert!(failed.is_err());
    let order = case.reached(&told);
    assert_eq!(case.store.uploads.open(), 1);
    assert_eq!(case.cancel(&order), Ok(Cancelled::Stopped));
    assert_eq!(case.store.uploads.open(), 0);
    assert_eq!(
        case.cancel(&order),
        Ok(Cancelled::Stopped),
        "twice is as once"
    );

    let mut finished = Case::new("cancelled-late", Store::new(4, |it| it));
    let (_, told) = finished.send(&finished.order);
    finished.order = finished.reached(&told[..told.len() - 1]);
    let item = finished.store.items()[0].id.parse().unwrap();
    assert_eq!(
        finished.cancel(&finished.order),
        Ok(Cancelled::Arrived(item))
    );
}

#[test]
fn a_file_that_is_gone_or_changed_since_is_refused() {
    let case = Case::new(
        "changed",
        Store::new(4, |it| it.fails("PATCH", 2, Fault::Refused(403))),
    );
    let (_, told) = case.send(&case.order);
    let order = case.reached(&told);
    std::fs::write(&order.path, "another tape entirely").unwrap();
    let changed = case.send(&order).0.unwrap_err().to_string();
    assert!(changed.contains("changed"), "{changed}");
    std::fs::remove_file(&order.path).unwrap();
    let gone = case.send(&order).0.unwrap_err().to_string();
    assert!(gone.contains("can't read"), "{gone}");
    assert!(case.store.items().is_empty());
}

/// Each ticket is noted before a byte of the file is sent for it, also the one after the service forgot the first.
#[test]
fn a_ticket_is_noted_before_anything_is_sent() {
    let store = Store::new(4, |it| it.fails("PATCH", 3, Fault::Forgotten));
    let case = Case::new("noted", store);
    let (placed, told, noted) = case.send_noting(&case.order);
    assert!(placed.is_ok(), "{placed:?}");
    let [(first, 0), (second, 0)] = &noted[..] else {
        panic!("{noted:?}");
    };
    assert_ne!(first, second);
    let known = |ticket: &Ticket| Reached::Sending(ticket.clone());
    let reached: Vec<&Reached> = told.iter().map(|now| &now.reached).collect();
    assert!(reached.contains(&&known(first)) && reached.contains(&&known(second)));

    let case = Case::new(
        "noted-before",
        Store::new(4, |it| it.fails("PATCH", 2, Fault::Refused(403))),
    );
    let (_, told) = case.send(&case.order);
    let (placed, _, noted) = case.send_noting(&case.reached(&told));
    assert!(placed.is_ok(), "{placed:?}");
    assert_eq!(noted, [], "it was noted by whoever has it");
}
