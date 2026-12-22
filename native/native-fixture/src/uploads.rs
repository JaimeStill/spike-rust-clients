//! Resumable uploads, as go-web-sdk v0.22.0's `upload/handler.go` serves them, and what can go wrong with them.

use std::collections::HashMap;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};

use native_http::digest::Digest;

use crate::server::{Received, reply};

const OFFSET: &str = "https://iana.org/assignments/http-problem-types#mismatching-upload-offset";

/// What goes wrong with one request.
#[derive(Debug)]
pub enum Fault {
    /// The connection breaks once this many bytes of the body have arrived, and nothing is appended.
    Torn(usize),
    /// The request is carried out, and the connection breaks before its answer.
    Unanswered,
    /// The service answers with this status and does nothing.
    Refused(u16),
    /// The last piece is appended and the file can't be stored, so the upload stays whole and open.
    Unstored,
    /// The request is carried out, and answered once the test says so.
    Held(Receiver<()>),
    /// Every upload is gone before the request is looked at, as if it had expired.
    Forgotten,
}

/// What the whole file is answered with, from its name, its media type, and its bytes: a status and JSON.
type Finish = dyn Fn(&str, &str, &[u8]) -> (u16, String) + Send + Sync;

/// The uploads a service holds.
#[derive(Clone)]
pub struct Uploads {
    held: Arc<Mutex<Held>>,
    finish: Arc<Finish>,
}

struct Held {
    limit: usize,
    open: HashMap<String, Open>,
    made: usize,
    seen: HashMap<String, usize>,
    faults: Vec<(&'static str, usize, Fault)>,
    finished: Vec<Vec<u8>>,
}

struct Open {
    length: usize,
    digest: String,
    name: String,
    media_type: String,
    bytes: Vec<u8>,
}

impl Uploads {
    /// Uploads whose pieces hold at most `limit` bytes. `finish` answers for each file once it is whole.
    pub fn new(
        limit: usize,
        finish: impl Fn(&str, &str, &[u8]) -> (u16, String) + Send + Sync + 'static,
    ) -> Self {
        Self {
            held: Arc::new(Mutex::new(Held {
                limit,
                open: HashMap::new(),
                made: 0,
                seen: HashMap::new(),
                faults: Vec::new(),
                finished: Vec::new(),
            })),
            finish: Arc::new(finish),
        }
    }

    /// Has `fault` befall the request with `method` that is the `number`th, counted from 1.
    pub fn fails(self, method: &'static str, number: usize, fault: Fault) -> Self {
        self.held().faults.push((method, number, fault));
        self
    }

    /// Holds the answer of a request, as [`fails`](Self::fails) counts them, until the sender says so.
    pub fn holds(self, method: &'static str, number: usize) -> (Self, Sender<()>) {
        let (sender, receiver) = channel();
        (self.fails(method, number, Fault::Held(receiver)), sender)
    }

    /// The files that became whole, in order.
    pub fn finished(&self) -> Vec<Vec<u8>> {
        self.held().finished.clone()
    }

    /// How many bytes have arrived in the uploads that are open.
    pub fn sent(&self) -> usize {
        self.held().open.values().map(|open| open.bytes.len()).sum()
    }

    /// How many uploads are open.
    pub fn open(&self) -> usize {
        self.held().open.len()
    }

    /// Where a request's body breaks off, if it does. A service asks this before it reads the body.
    pub fn tear(&self, request: &Received) -> Option<usize> {
        let mut held = self.held();
        let (method, _) = request.line.split_once(' ').unwrap();
        let number = held.seen.entry(method.to_owned()).or_default();
        *number += 1;
        let number = *number;
        let faults = &mut held.faults;
        let found = faults.iter().position(|(on, nth, fault)| {
            *on == method && *nth == number && matches!(fault, Fault::Torn(_))
        })?;
        match faults.remove(found) {
            (_, _, Fault::Torn(after)) => Some(after),
            _ => None,
        }
    }

    /// Answers a request to the uploads, after [`tear`](Self::tear) was asked about it.
    pub fn answer(&self, request: &Received, stream: &mut TcpStream) {
        let (method, target) = request.line.split_once(' ').unwrap();
        let fault = {
            let mut held = self.held();
            let number = held.seen.get(method).copied().unwrap_or(0);
            let faults = &mut held.faults;
            let found = faults
                .iter()
                .position(|(on, nth, _)| *on == method && *nth == number);
            found.map(|found| faults.remove(found).2)
        };
        match &fault {
            Some(Fault::Refused(status)) => {
                return problem(stream, *status, "T", &[], "about:blank", "");
            }
            Some(Fault::Forgotten) => self.held().open.clear(),
            _ => {}
        }
        let is_unstored = matches!(fault, Some(Fault::Unstored));
        let answer = self.carry_out(method, target, request, is_unstored);
        match fault {
            Some(Fault::Unanswered) => return,
            Some(Fault::Held(until)) => _ = until.recv(),
            _ => {}
        }
        answer(stream);
    }

    fn carry_out(
        &self,
        method: &str,
        target: &str,
        request: &Received,
        is_unstored: bool,
    ) -> Box<dyn FnOnce(&mut TcpStream)> {
        let id = target.rsplit('/').next().unwrap().to_owned();
        let mut held = self.held();
        let most = held.limit;
        let limit = format!("max-append-size={most}, max-age=86400");
        if method == "POST" {
            return create(&mut held, target, request, limit);
        }
        let Some(open) = held.open.get_mut(&id) else {
            let is_head = method == "HEAD";
            return Box::new(move |stream| {
                let headers = [("Upload-Complete", "?0")];
                let headers = if is_head { &[][..] } else { &headers };
                if is_head {
                    let length = [("Content-Length", "120")];
                    return reply(stream, 404, &length, b"");
                }
                problem(stream, 404, "", headers, "about:blank", "");
            });
        };
        let offset = open.bytes.len();
        match method {
            "HEAD" => {
                let length = open.length.to_string();
                Box::new(move |stream| {
                    let headers = [
                        ("Cache-Control", "no-store"),
                        ("Upload-Length", &length),
                        ("Upload-Limit", &limit),
                        ("Upload-Offset", &offset.to_string()),
                    ];
                    reply(stream, 204, &headers, b"");
                })
            }
            "DELETE" => {
                held.open.remove(&id);
                Box::new(|stream| reply(stream, 204, &[], b""))
            }
            "PATCH" => {
                assert_eq!(
                    request.header("content-type"),
                    Some("application/partial-upload")
                );
                let is_last = request.header("upload-complete").unwrap() == "?1";
                let at: usize = request.header("upload-offset").unwrap().parse().unwrap();
                if request.bytes.len() > most {
                    return Box::new(|stream| {
                        let headers = [("Upload-Complete", "?0")];
                        problem(stream, 413, "too large", &headers, "about:blank", "");
                    });
                }
                if at != offset {
                    return Box::new(move |stream| {
                        let offset = offset.to_string();
                        let headers = [("Upload-Complete", "?0"), ("Upload-Offset", &*offset)];
                        let extra =
                            format!(r#","expected-offset":{offset},"provided-offset":{at}"#);
                        problem(stream, 409, "the offset differs", &headers, OFFSET, &extra);
                    });
                }
                let digest = request.header("content-digest").unwrap();
                assert_eq!(digest, field(&request.bytes), "the piece is what was sent");
                open.bytes.extend_from_slice(&request.bytes);
                let end = open.bytes.len();
                assert!(
                    end <= open.length,
                    "a piece runs past the announced length of the file"
                );
                if !is_last {
                    return Box::new(move |stream| {
                        let headers = [
                            ("Upload-Complete", "?0"),
                            ("Upload-Offset", &end.to_string()),
                        ];
                        reply(stream, 204, &headers, b"");
                    });
                }
                assert_eq!(end, open.length, "the last piece ends at the file's end");
                let whole = [("Upload-Complete", "?1")];
                if field(&open.bytes) != open.digest {
                    held.open.remove(&id);
                    return Box::new(move |stream| {
                        let detail = "the whole file does not match the creation's Repr-Digest; the upload is failed";
                        problem(stream, 400, detail, &whole, "about:blank", "");
                    });
                }
                if is_unstored {
                    return Box::new(move |stream| {
                        problem(stream, 503, "", &whole, "about:blank", "");
                    });
                }
                let open = held.open.remove(&id).unwrap();
                let (status, body) = (self.finish)(&open.name, &open.media_type, &open.bytes);
                held.finished.push(open.bytes);
                Box::new(move |stream| {
                    let headers = [whole[0], ("Content-Type", "application/json")];
                    reply(stream, status, &headers, body.as_bytes());
                })
            }
            _ => panic!("the service has no {method}"),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap()
    }
}

fn create(
    held: &mut Held,
    target: &str,
    request: &Received,
    limit: String,
) -> Box<dyn FnOnce(&mut TcpStream)> {
    assert_eq!(request.header("upload-complete"), Some("?0"));
    let name = request.header("content-disposition").unwrap();
    let name = name.strip_prefix("attachment; filename*=UTF-8''").unwrap();
    held.made += 1;
    let id = format!("7c1fd9a4-5b0e-4d1c-9d0a-{:012}", held.made);
    let open = Open {
        length: request.header("upload-length").unwrap().parse().unwrap(),
        digest: request.header("repr-digest").unwrap().to_owned(),
        name: native_core::escape::unescape(name).unwrap(),
        media_type: request.header("content-type").unwrap().to_owned(),
        bytes: Vec::new(),
    };
    held.open.insert(id.clone(), open);
    let location = format!("{target}/{id}");
    Box::new(move |stream| {
        let headers = [
            ("Location", &*location),
            ("Upload-Complete", "?0"),
            ("Upload-Limit", &limit),
            ("Upload-Offset", "0"),
        ];
        reply(stream, 201, &headers, b"");
    })
}

fn problem(
    stream: &mut TcpStream,
    status: u16,
    detail: &str,
    headers: &[(&str, &str)],
    kind: &str,
    extra: &str,
) {
    let mut all = vec![("Content-Type", "application/problem+json")];
    all.extend_from_slice(headers);
    let detail = serde_json::to_string(detail).unwrap();
    let body = format!(
        r#"{{"detail":{detail},"instance":"/api/x","request_id":"1","status":{status},"title":"T","type":"{kind}"{extra}}}"#
    );
    reply(stream, status, &all, body.as_bytes());
}

/// A digest as the service writes and compares it, made here apart from the client's own writing of it.
fn field(bytes: &[u8]) -> String {
    let digest = Digest::of(bytes);
    let bits: String = digest
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:08b}"))
        .collect();
    let digits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for group in bits.as_bytes().chunks(6) {
        let group = format!("{:0<6}", std::str::from_utf8(group).unwrap());
        let digit = usize::from_str_radix(&group, 2).unwrap();
        text.push(digits.as_bytes()[digit].into());
    }
    format!("sha-256=:{text}=:")
}
