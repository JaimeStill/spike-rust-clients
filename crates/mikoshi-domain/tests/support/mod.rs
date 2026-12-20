//! A Mikoshi on loopback that gives scripted answers in order, the last one to every request after it,
//! and keeps what it was asked.

#![allow(
    dead_code,
    reason = "each test file compiles this module and uses its own part of it"
)]

pub mod live;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use mikoshi_domain::contexts::Name;
use mikoshi_domain::filter::{Condition, Field, FieldKind, Op};
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::search::{Answer, Conditions, Query, SEARCH_FIELDS, Search, Searches};
use native_sdk::client::{Access, Client, Options};
use native_sdk::runtime::Runtime;

/// A context below the root.
pub const SHARE: &str = "01a28f0b-3d44-7819-b12b-6370056b3a0d";
/// Another.
pub const TOUR: &str = "01a28f0b-3ce0-7d80-9bdd-ba3867b559d0";
/// The root.
pub const ROOT: &str = "00000000-0000-0000-0000-000000000000";
/// An item.
pub const PDF: &str = "01a28f0b-3eec-75b9-aec5-0934197bad57";
/// A digest.
pub const DIGEST: &str = "a642f8ff846b15c795a8c0de284790a8bc7aecf59be0dc20c6785d4d52e41361";

/// A request, byte for byte as it arrived, but for the HTTP version its first line ended in.
#[derive(Debug, PartialEq)]
pub struct Received {
    pub line: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Received {
    /// The value of the header `name`, whose case doesn't matter.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(header, _)| header.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }
}

pub struct Service {
    address: SocketAddr,
    requests: Receiver<Received>,
    runtime: Runtime,
}

impl Service {
    pub fn new<B: Into<String>>(answers: impl IntoIterator<Item = (u16, B)>) -> Self {
        let answers: Vec<(u16, String)> = answers
            .into_iter()
            .map(|(status, body)| (status, body.into()))
            .collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, requests) = channel();
        thread::spawn(move || {
            for (index, stream) in listener.incoming().enumerate() {
                let mut stream = stream.unwrap();
                let Some(request) = read(&mut stream) else {
                    continue;
                };
                _ = sender.send(request);
                let (status, body) = &answers[index.min(answers.len() - 1)];
                respond(&mut stream, *status, body);
            }
        });
        Self {
            address,
            requests,
            runtime: Runtime::new().unwrap(),
        }
    }

    pub fn client(&self) -> Client {
        self.client_with(Access::ReadWrite, Options::default())
    }

    pub fn client_with(&self, access: Access, options: Options) -> Client {
        Client::new(&format!("http://{}/api", self.address), access, options).unwrap()
    }

    pub fn wait<F: Future>(&self, work: F) -> F::Output {
        self.runtime.block_on(work)
    }

    /// The first line of the next request, without the HTTP version.
    pub fn line(&self) -> String {
        self.received().line
    }

    pub fn received(&self) -> Received {
        self.requests.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    /// Whether every request was taken. An operation that has returned sent all it ever will.
    pub fn is_done(&self) -> bool {
        self.requests.try_recv().is_err()
    }
}

/// A problem as Mikoshi writes one, with `extra` members such as `,"descendants":3`.
pub fn problem(status: u16, detail: &str, extra: &str) -> (u16, String) {
    let detail = serde_json::to_string(detail).unwrap();
    let body = format!(
        r#"{{"detail":{detail},"instance":"/api/x","request_id":"1","status":{status},"title":"T","type":"about:blank"{extra}}}"#
    );
    (status, body)
}

pub fn context(id: &str, parent: &str, name: &str) -> String {
    format!(
        r#"{{"id":"{id}","parent_id":"{parent}","name":"{name}","kind":"explicit","filter":null,"created_at":"2026-12-19T16:03:28.196709Z"}}"#
    )
}

pub fn root() -> String {
    context(ROOT, "", "root").replace(r#""parent_id":"""#, r#""parent_id":null"#)
}

pub fn item(id: &str, name: &str) -> String {
    format!(
        r#"{{"id":"{id}","type":"file","name":"{name}","media_type":"application/pdf","sha256":"{DIGEST}","size":745752,"route":"document","kind":"pdf","duration":null,"created_at":"2026-12-19T16:03:28.618877Z","contexts":["{SHARE}"],"ingest":"completed"}}"#
    )
}

pub fn page(items: &[String]) -> String {
    let (items, size) = (items.join(","), items.len());
    format!(r#"{{"items":[{items}],"page":1,"size":20,"total":{size},"more":false}}"#)
}

pub fn context_id(text: &str) -> ContextId {
    text.parse().unwrap()
}

pub fn pdf() -> ItemId {
    PDF.parse().unwrap()
}

pub fn runtime() -> Runtime {
    Runtime::new().unwrap()
}

/// `conditions` and one more, on a field the service has never heard of.
pub fn misplaced(conditions: Conditions) -> Conditions {
    const ELSEWHERE: Field = Field {
        name: "elsewhere",
        kind: FieldKind::Number,
        ops: &[Op::Eq],
    };
    let mut all = conditions.as_slice().to_vec();
    all.push(Condition::parse(&ELSEWHERE, Op::Eq, "1").unwrap());
    Conditions::new(all).unwrap()
}

pub fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

pub fn condition(fields: &[Field], param: &str, text: &str) -> Condition {
    Condition::from_param(fields, param, text).unwrap()
}

pub fn conditions(params: &[(&str, &str)]) -> Vec<Condition> {
    params
        .iter()
        .map(|(name, text)| condition(SEARCH_FIELDS, name, text))
        .collect()
}

pub fn search(text: &str, params: &[(&str, &str)]) -> Search {
    Search {
        context: ContextId::ROOT,
        query: Query::new(text).unwrap(),
        conditions: Conditions::new(conditions(params)).unwrap(),
        size: None,
    }
}

pub fn occurrence(item: &str, source: &str) -> String {
    format!(
        r#"{{"item_id":"{item}","source":"{source}","chunk":{{"source_text_sha256":"{DIGEST}","chunker":1,"index":0}},"span":{{"start":0,"end":8}}}}"#
    )
}

pub fn hit(text: &str, occurrences: &[String]) -> String {
    let (text, occurrences) = (serde_json::to_string(text).unwrap(), occurrences.join(","));
    format!(
        r#"{{"text_sha256":"{DIGEST}","text":{text},"score":0.0163,"ranks":{{"lexical":null,"semantic":1}},"occurrences":[{occurrences}]}}"#
    )
}

pub fn answer(hits: &[String], semantic: &str) -> String {
    format!(r#"{{"hits":[{}],"semantic":{semantic}}}"#, hits.join(","))
}

pub fn found(text: &str) -> Answer {
    let body = answer(
        &[hit(text, &[occurrence(PDF, "output")])],
        r#"{"ran":true}"#,
    );
    let service = Service::new([(200, body)]);
    service
        .wait(Searches::new(service.client()).run(&search("a", &[])))
        .unwrap()
}

pub fn snippet(text: &str, query: &str) -> String {
    found(text)
        .matches(&Query::new(query).unwrap(), &[])
        .found
        .remove(0)
        .snippet
}

pub fn field(name: &str) -> &'static Field {
    SEARCH_FIELDS
        .iter()
        .find(|field| field.name == name)
        .unwrap()
}

pub fn read(stream: &mut TcpStream) -> Option<Received> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).ok()? == 0 {
            return None;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let mut lines = head.lines();
    let line = lines.next().unwrap().strip_suffix(" HTTP/1.1").unwrap();
    let mut request = Received {
        line: line.to_owned(),
        headers: lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        body: String::new(),
    };
    let length = request.header("content-length").unwrap_or("0");
    let mut body = vec![0; length.parse().unwrap()];
    stream.read_exact(&mut body).ok()?;
    request.body = String::from_utf8(body).unwrap();
    Some(request)
}

/// Blocks until the client has read what it wanted and closed its side.
pub fn wait_for_close(stream: &mut TcpStream) {
    _ = stream.read(&mut [0]);
}

pub fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let media_type = if status < 400 {
        "application/json"
    } else {
        "application/problem+json"
    };
    let length = body.len();
    let answer = format!(
        "HTTP/1.1 {status} T\r\ncontent-type: {media_type}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
    );
    _ = stream.write_all(answer.as_bytes());
}
