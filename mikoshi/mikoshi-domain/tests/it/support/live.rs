//! This experiment's own Mikoshi. Its address is fixed, so that no test can write to another.

use native_fixture::server::once;
use std::io::{Read, Write};
use std::net::TcpStream;

use mikoshi_domain::contexts::Contexts;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::Items;
use mikoshi_fixture::own::own;
use native_core::request::Access;
use native_http::client::{Client, Options};
use native_http::runtime::Runtime;

/// The name of the record a test makes, which another test running beside it passes over.
pub const RECORD: &str = "mikoshi-domain-test.json";

pub fn client(access: Access) -> Client {
    Client::new(&format!("http://{}/api", own()), access, Options::default()).unwrap()
}

/// Makes a small record by hand, since no operation makes items yet.
pub fn create_record(name: &str) -> ItemId {
    let body = format!(r#"{{"made by":"{name}"}}"#);
    let length = body.len();
    let mut stream = TcpStream::connect(own()).unwrap();
    let request = format!(
        "POST /api/items HTTP/1.1\r\nhost: {}\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-disposition: attachment; filename=\"{RECORD}\"\r\ncontent-length: {length}\r\n\r\n{body}",
        own()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (_, id) = answer.split_once(r#"{"id":""#).unwrap();
    id[..36].parse().unwrap()
}

/// Removes what a test made when it ends early. What is gone already stays so.
pub struct Cleanup {
    client: Client,
    contexts: Vec<ContextId>,
    items: Vec<ItemId>,
}

impl Cleanup {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            contexts: Vec::new(),
            items: Vec::new(),
        }
    }

    pub fn context(&mut self, id: ContextId) {
        self.contexts.push(id);
    }

    pub fn item(&mut self, id: ItemId) {
        self.items.push(id);
    }
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        let contexts = Contexts::new(self.client.clone());
        let items = Items::new(self.client.clone());
        Runtime::new().unwrap().block_on(async {
            for &id in &self.contexts {
                if let Err(Error::Unconfirmed { descendants }) =
                    contexts.delete(id, 0, &once()).await
                {
                    _ = contexts.delete(id, descendants, &once()).await;
                }
            }
            for &id in &self.items {
                _ = items.delete(id, &once()).await;
            }
        });
    }
}
