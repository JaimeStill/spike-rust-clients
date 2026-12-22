//! Writes that are safe to send again: each carries the key of the write it is an attempt at, and the version it
//! expects, so that a service that keeps keys and versions applies it once and never over someone else's change.

use native_core::error::Error;
use native_fixture::ledger::Ledger;
use native_http::client::Client;

use crate::support::runtime;

#[test]
fn a_write_sent_again_after_its_answer_was_lost_is_applied_once() {
    let (ledger, service) = Ledger::serve(1);
    let client = service.client();
    let runtime = runtime();
    let write = client.write();
    let lost = runtime.block_on(client.post::<u32>(&["notes"], "hello", &write));
    assert!(matches!(lost, Err(Error::Network(_))), "{lost:?}");
    assert_eq!(ledger.notes(), ["hello"], "the service did it all the same");
    let again = runtime.block_on(client.post::<u32>(&["notes"], "hello", &write));
    assert_eq!(again, Ok(1), "the first answer, given again");
    assert_eq!(ledger.notes(), ["hello"]);
    let keys: Vec<_> = service
        .arrived()
        .iter()
        .map(|it| it.header("idempotency-key").map(str::to_owned))
        .collect();
    assert_eq!(
        keys,
        [Some(write.key.to_string()), Some(write.key.to_string())]
    );
}

#[test]
fn each_write_has_a_key_of_its_own_on_every_client() {
    let (ledger, service) = Ledger::serve(0);
    let [first, second] = [service.client(), service.client()];
    let runtime = runtime();
    let writes = [first.write(), first.clone().write(), second.write()];
    for (index, write) in writes.iter().enumerate() {
        let sent = runtime.block_on(first.post::<u32>(&["notes"], &index.to_string(), write));
        assert_eq!(sent, Ok(index as u32 + 1));
    }
    assert_eq!(ledger.notes(), ["0", "1", "2"]);
}

#[test]
fn a_write_against_a_version_someone_changed_is_refused_and_their_change_kept() {
    let (ledger, service) = Ledger::serve(0);
    let client = service.client();
    let runtime = runtime();
    let read = runtime
        .block_on(client.get_tagged::<Vec<String>>(&["notes"], &[]))
        .unwrap();
    assert_eq!(read.value, Vec::<String>::new());
    let tag = read.tag.expect("the service gives a version");
    ledger.add("theirs");
    let mine = client.write().expecting(Some(tag.clone()));
    let refused = runtime
        .block_on(client.put::<u32>(&["notes"], &["mine"], &mine))
        .unwrap_err();
    assert!(refused.is_stale(), "{refused:?}");
    assert_eq!(ledger.notes(), ["theirs"]);
    assert_eq!(service.arrived()[1].header("if-match"), Some(tag.as_str()));
}

#[test]
fn a_write_with_the_version_it_read_is_applied() {
    let (ledger, service) = Ledger::serve(0);
    let client: Client = service.client();
    let runtime = runtime();
    ledger.add("theirs");
    let read = runtime
        .block_on(client.get_tagged::<Vec<String>>(&["notes"], &[]))
        .unwrap();
    assert_eq!(read.value, ["theirs"]);
    let mine = client.write().expecting(read.tag);
    let sent = runtime.block_on(client.put::<u32>(&["notes"], &["theirs", "mine"], &mine));
    assert_eq!(sent, Ok(2));
    assert_eq!(ledger.notes(), ["theirs", "mine"]);
}
