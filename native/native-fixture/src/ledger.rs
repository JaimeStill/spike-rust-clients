//! A service that keeps one list of notes and makes writes to it safe to send again, as a service that follows
//! the standards does: it keeps the `Idempotency-Key` of each write it applied, after the IETF HTTPAPI working
//! group's draft, and answers a key it has seen with what it answered then; and it gives the list a version in
//! an `ETag`, and refuses with 412 a write whose `If-Match` names another (RFC 9110 §13.1.1).
//!
//! - `GET /api/notes` answers the notes, a JSON list of strings, with the list's version.
//! - `POST /api/notes` adds the note its body holds, a JSON string, and answers 201 with the notes' count.
//! - `PUT /api/notes` replaces the notes with its body, a JSON list, and answers 200 with the count.
//!
//! A write without a key, or with one that isn't a Structured Field String (RFC 8941), is refused with 400; a key
//! sent again with another request, with 422; as the draft says. A test can have the ledger lose the answers to the first few writes it applies, as a connection that
//! breaks after the service has done the work and before its answer arrives.

use std::collections::HashMap;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use crate::server::{Received, Service, reply};

/// The notes and what the ledger remembers of the writes.
#[derive(Debug, Default)]
struct Book {
    notes: Vec<String>,
    version: u64,
    /// Each key applied, with the request it came with and the answer it was given.
    seen: HashMap<String, (String, u16, String)>,
    /// How many answers to applied writes are still to be lost.
    losing: usize,
}

/// The ledger's notes, as a test reads them.
#[derive(Debug, Clone)]
pub struct Ledger {
    book: Arc<Mutex<Book>>,
}

impl Ledger {
    /// A ledger with no notes, served on loopback, which loses the answers to the first `lost` writes it applies.
    pub fn serve(lost: usize) -> (Self, Service) {
        let book = Arc::new(Mutex::new(Book {
            losing: lost,
            ..Book::default()
        }));
        let ledger = Self { book: book.clone() };
        let service = Service::handled(move |request, stream| handle(&book, request, stream));
        (ledger, service)
    }

    /// The notes it holds.
    pub fn notes(&self) -> Vec<String> {
        self.book.lock().unwrap().notes.clone()
    }

    /// Adds a note as another client would, which changes the list's version.
    pub fn add(&self, note: &str) {
        let mut book = self.book.lock().unwrap();
        book.notes.push(note.to_owned());
        book.version += 1;
    }
}

fn handle(book: &Mutex<Book>, request: &Received, stream: &mut TcpStream) {
    let mut book = book.lock().unwrap();
    let tag = |book: &Book| format!("\"v{}\"", book.version);
    let problem = |status: u16, detail: &str| {
        (
            status,
            format!(r#"{{"status":{status},"title":"T","detail":"{detail}"}}"#),
        )
    };
    let (status, body) = match request.line.as_str() {
        "GET /api/notes" => {
            let body = serde_json::to_string(&book.notes).unwrap();
            let headers = [("Content-Type", "application/json"), ("ETag", &tag(&book))];
            reply(stream, 200, &headers, body.as_bytes());
            return;
        }
        "POST /api/notes" | "PUT /api/notes" => {
            let fingerprint = format!("{}\n{}", request.line, request.body);
            match request.header("idempotency-key") {
                None => problem(400, "a write needs an Idempotency-Key"),
                Some(key) if !is_string(key) => problem(400, "an Idempotency-Key is a String"),
                Some(key) => match book.seen.get(key) {
                    Some((sent, status, body)) if *sent == fingerprint => (*status, body.clone()),
                    Some(_) => problem(422, "the key was sent with another request"),
                    None => {
                        let expected = request.header("if-match");
                        let answer = if expected.is_some_and(|it| it != tag(&book)) {
                            problem(412, "the notes have changed")
                        } else {
                            apply(&mut book, request)
                        };
                        book.seen
                            .insert(key.to_owned(), (fingerprint, answer.0, answer.1.clone()));
                        if answer.0 < 300 && book.losing > 0 {
                            book.losing -= 1;
                            return;
                        }
                        answer
                    }
                },
            }
        }
        _ => problem(404, "no such route"),
    };
    let media_type = if status < 400 {
        "application/json"
    } else {
        "application/problem+json"
    };
    let headers = [("Content-Type", media_type), ("ETag", &tag(&book))];
    reply(stream, status, &headers, body.as_bytes());
}

/// Whether `value` is a Structured Field String, RFC 8941 §3.3.3. One with an escape is none here, though the
/// standard has it, since no client of ours sends one.
fn is_string(value: &str) -> bool {
    let inner = value.strip_prefix('"').and_then(|it| it.strip_suffix('"'));
    inner.is_some_and(|it| {
        it.bytes()
            .all(|byte| matches!(byte, 0x20..=0x7E) && byte != b'"' && byte != b'\\')
    })
}

fn apply(book: &mut Book, request: &Received) -> (u16, String) {
    if request.line.starts_with("POST") {
        book.notes
            .push(serde_json::from_str(&request.body).unwrap());
        book.version += 1;
        return (201, book.notes.len().to_string());
    }
    book.notes = serde_json::from_str(&request.body).unwrap();
    book.version += 1;
    (200, book.notes.len().to_string())
}
