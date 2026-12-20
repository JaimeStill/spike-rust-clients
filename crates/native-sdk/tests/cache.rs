//! Content that was fetched once is found again only while it is still what it was.

#[cfg(test)]
mod support;

use std::fs;
use std::time::{Duration, SystemTime};

use mikoshi_fixture::server::reply;
use native_sdk::cache::Cache;
use native_sdk::digest::Digest;
use native_sdk::download::Promise;
use native_sdk::error::Error;
use support::{Service, folder};

#[test]
fn what_was_fetched_is_found_until_it_is_damaged_or_makes_room() {
    let folder = folder("cache");
    let service = Service::handled(|request, stream| {
        let letter = request.line.as_bytes()[request.line.len() - 1];
        reply(stream, 200, &[("Content-Length", "100")], &[letter; 100]);
    });
    let cache = Cache::new(folder.join("held"), 250);
    let promise = |letter: u8| Promise {
        length: 100,
        digest: Digest::of(&[letter; 100]),
    };
    let client = service.client();
    let put = |letter: &str, promise| {
        service.wait(async {
            let download = client.download(&[letter]).await?;
            cache.put(download, promise, |_| {}).await
        })
    };
    let find = |letter| service.wait(cache.find(&promise(letter))).unwrap();

    assert_eq!(find(b'a'), None);
    let a = put("a", promise(b'a')).unwrap();
    assert_eq!(find(b'a'), Some(a.clone()));
    let lied = put("b", promise(b'c'));
    assert!(matches!(lied, Err(Error::Corrupt(_))), "{lied:?}");
    assert_eq!(find(b'c'), None);

    let long_ago = SystemTime::now() - Duration::from_secs(60 * 60 * 48);
    let left = folder.join("held/.x.1-1.part");
    let fresh = folder.join("held/.y.1-1.part");
    fs::write(&fresh, "half").unwrap();
    fs::write(&left, "half").unwrap();
    let dated = |path| fs::File::options().write(true).open(path).unwrap();
    dated(&left).set_modified(long_ago).unwrap();
    let b = put("b", promise(b'b')).unwrap();
    assert!(!left.exists() && fresh.exists());
    dated(&b).set_modified(long_ago).unwrap();
    put("c", promise(b'c')).unwrap();
    assert_eq!(find(b'b'), None, "the oldest made room");
    assert!(find(b'a').is_some() && find(b'c').is_some());

    fs::write(&a, [b'!'; 100]).unwrap();
    assert_eq!(find(b'a'), None);
}
