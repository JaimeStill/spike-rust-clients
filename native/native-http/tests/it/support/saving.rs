//! Downloads saved over a file that is there already.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use native_core::error::Error;
use native_core::request::Access;
use native_fixture::server::reply;
use native_http::client::Options;
use native_http::digest::Digest;
use native_http::download::Promise;

use super::{Script, Service, folder};

pub const CONTENT: &[u8] = b"what was said on the tape";

pub fn promise() -> Promise {
    Promise {
        length: CONTENT.len() as u64,
        digest: Digest::of(CONTENT),
    }
}

pub fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Saves what `script` sends over a file that is there already.
pub fn saved(
    test: &str,
    script: &'static [Script],
    options: Options,
) -> (Result<(), Error>, String) {
    let folder = folder(test);
    let to = folder.join("tape.txt");
    fs::write(&to, "older").unwrap();
    let service = Service::scripted(script);
    let client = service.client_with(Access::ReadOnly, options);
    let told = Mutex::new(Vec::new());
    let result = service.wait(async {
        let download = client.download(&["content"]).await?;
        let tell = |written| told.lock().unwrap().push(written);
        download.save(&to, promise(), None, tell).await
    });
    assert_eq!(names(&folder), ["tape.txt"], "nothing is left behind");
    if result.is_ok() {
        assert_eq!(told.lock().unwrap().last(), Some(&promise().length));
    }
    (result, fs::read_to_string(to).unwrap())
}

pub fn whole(stream: &mut std::net::TcpStream, body: &[u8], length: &str) {
    reply(stream, 200, &[("Content-Length", length)], body);
}
