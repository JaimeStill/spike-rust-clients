//! A file arrives whole, whatever happens on the way, or isn't said to have arrived.

use std::fs;
use std::time::{Duration, Instant};

use crate::support::uploading::{
    Case, Change, MIB, PATH, arrived, bytes, changed_by, paused, quick, uploads,
};
use crate::support::{Service, folder, runtime};
use native_core::error::Error;
use native_core::request::Access;
use native_fixture::uploads::Fault;
use native_http::client::Options as ClientOptions;
use native_http::file::Source;
use native_http::upload::{Options, Patience, Progress, Upload};

#[test]
fn a_file_arrives_in_pieces_and_says_how_far_it_is() {
    let uploads = uploads(4 * MIB);
    let length = 9 * MIB + 5;
    let case = Case::new("pieces", &uploads, length);
    let mut upload = case.upload();
    let (answer, told) = case.send(&mut upload);
    assert_eq!(answer, Ok(arrived(length)));
    assert_eq!(uploads.finished(), [bytes(length)]);
    let pieces = [
        "POST",
        "PATCH 0",
        &format!("PATCH {}", 4 * MIB),
        &format!("PATCH {}", 8 * MIB),
    ];
    assert_eq!(case.requests(), pieces);

    let read = |it: &Progress| matches!(it, Progress::Reading(_));
    let reading = told.iter().filter(|it| read(it)).cloned();
    let blocks = [4 * MIB, 8 * MIB, length].map(|it| Progress::Reading(it as u64));
    assert_eq!(reading.collect::<Vec<_>>(), blocks);
    let begun = told
        .iter()
        .position(|it| matches!(it, Progress::Begun(_)))
        .unwrap();
    assert!(told[begun + 1..].iter().all(|it| !read(it)));
    let sent: Vec<u64> = told
        .iter()
        .filter_map(|it| match it {
            Progress::Sending { sent, .. } => Some(*sent),
            _ => None,
        })
        .collect();
    assert!(sent.is_sorted());
    assert!(sent.len() > 100, "it is told more often than once a piece");
    assert_eq!(sent.last(), Some(&(length as u64)));
    assert_eq!(told.last(), Some(&Progress::Finishing));
    // What the service keeps is what it answered with, a piece at a time, whatever was on its way meanwhile. Its answer to
    // the last piece is the end.
    let kept = told.iter().filter_map(|it| match it {
        Progress::Sending { kept, .. } => Some(*kept),
        _ => None,
    });
    let mut kept: Vec<u64> = kept.collect();
    kept.dedup();
    assert_eq!(kept, [0, 4 * MIB, 8 * MIB].map(|it| it as u64));
}

#[test]
fn an_empty_file_arrives() {
    let uploads = uploads(MIB);
    let case = Case::new("empty", &uploads, 0);
    assert_eq!(case.send(&mut case.upload()).0, Ok(arrived(0)));
    assert_eq!(case.requests(), ["POST", "PATCH 0"]);
}

#[test]
fn pieces_are_as_small_as_the_service_asks() {
    let uploads = uploads(3 * MIB);
    let length = 8 * MIB;
    let case = Case::new("small", &uploads, length);
    assert_eq!(case.send(&mut case.upload()).0, Ok(arrived(length)));
    assert_eq!(uploads.finished(), [bytes(length)]);
    assert!(case.requests().len() > 3);
}

/// Breaks an upload of three pieces in each way and at each request, and looks at what arrived.
#[test]
fn whatever_breaks_the_file_arrives_once_and_whole() {
    let length = 9 * MIB;
    let faults: [fn() -> Fault; 6] = [
        || Fault::Torn(0),
        || Fault::Torn(MIB / 2),
        || Fault::Unanswered,
        || Fault::Refused(500),
        || Fault::Refused(408),
        || Fault::Refused(429),
    ];
    for piece in 1..=3 {
        for fault in faults {
            let what = format!("{:?} at piece {piece}", fault());
            let is_lost_at_the_end = piece == 3 && matches!(fault(), Fault::Unanswered);
            let uploads = uploads(4 * MIB).fails("PATCH", piece, fault());
            let case = Case::new("breaks", &uploads, length);
            let mut upload = case.upload();
            let (answer, told) = case.send(&mut upload);
            let waited = told.iter().filter(|it| matches!(it, Progress::Waiting(_)));
            assert_eq!(waited.count(), 1, "{what}");
            if is_lost_at_the_end {
                // The service finished and forgot it, and only its records can say so.
                assert_eq!(answer, Err(Error::UnknownUpload), "{what}");
            } else {
                assert_eq!(answer, Ok(arrived(length)), "{what}");
            }
            assert_eq!(uploads.finished(), [bytes(length)], "{what}");
            let requests = case.requests();
            let asked = requests.iter().position(|it| it == "HEAD").unwrap();
            assert_eq!(asked, piece + 1, "it asks before it sends again, {what}");
        }
    }
}

#[test]
fn a_creation_that_fails_is_tried_again() {
    for fault in [Fault::Unanswered, Fault::Refused(503)] {
        let uploads = uploads(MIB).fails("POST", 1, fault);
        let case = Case::new("creation", &uploads, 10);
        assert_eq!(case.send(&mut case.upload()).0, Ok(arrived(10)));
        assert_eq!(case.requests(), ["POST", "POST", "PATCH 0"]);
    }
}

#[test]
fn a_file_that_could_not_be_stored_is_finished_again_without_a_byte() {
    let uploads = uploads(MIB).fails("PATCH", 1, Fault::Unstored);
    let case = Case::new("unstored", &uploads, 10);
    assert_eq!(case.send(&mut case.upload()).0, Ok(arrived(10)));
    assert_eq!(case.requests(), ["POST", "PATCH 0", "HEAD", "PATCH 10"]);
    assert_eq!(uploads.finished(), [bytes(10)]);
}

#[test]
fn failures_in_a_row_end_it_and_sending_again_goes_on() {
    let uploads = uploads(MIB)
        .fails("PATCH", 2, Fault::Unanswered)
        .fails("HEAD", 1, Fault::Refused(502))
        .fails("HEAD", 2, Fault::Refused(502));
    let case = Case::new("row", &uploads, 2 * MIB + 1);
    let mut upload = case.upload();
    let (answer, _) = case.send(&mut upload);
    assert!(answer.unwrap_err().is_transient());
    assert_eq!(case.requests().len(), 5);
    let (answer, told) = case.send(&mut upload);
    assert_eq!(answer, Ok(arrived(2 * MIB + 1)));
    let reads = told.iter().any(|it| matches!(it, Progress::Reading(_)));
    assert!(!reads, "the file isn't read through again");
    assert_eq!(case.requests(), ["HEAD", &format!("PATCH {}", 2 * MIB)]);
    assert_eq!(uploads.finished(), [bytes(2 * MIB + 1)]);
}

/// Asking how far it is succeeds each time, which is no progress.
#[test]
fn a_piece_that_never_arrives_is_not_sent_for_ever() {
    let uploads = (1..=9).fold(uploads(MIB), |uploads, piece| {
        uploads.fails("PATCH", piece, Fault::Refused(503))
    });
    let case = Case::new("never", &uploads, 10);
    let (answer, _) = case.send(&mut case.upload());
    assert!(answer.unwrap_err().is_transient());
    let pieces = case.requests();
    let pieces = pieces.iter().filter(|it| *it == "PATCH 0");
    assert_eq!(pieces.count(), 3);
}

#[test]
fn an_upload_the_service_forgot_says_so_and_begins_anew() {
    for method in ["PATCH", "HEAD"] {
        let uploads = uploads(MIB).fails("PATCH", 1, Fault::Unanswered).fails(
            method,
            if method == "HEAD" { 1 } else { 2 },
            Fault::Forgotten,
        );
        let case = Case::new("forgotten", &uploads, 2 * MIB);
        let mut upload = case.upload();
        assert_eq!(case.send(&mut upload).0, Err(Error::UnknownUpload));
        assert_eq!(upload.ticket(), None);
        assert_eq!(case.send(&mut upload).0, Ok(arrived(2 * MIB)));
        assert_eq!(uploads.finished(), [bytes(2 * MIB)]);
    }
}

#[test]
fn a_refusal_ends_it_at_once() {
    let uploads = uploads(MIB).fails("PATCH", 1, Fault::Refused(400));
    let case = Case::new("refused", &uploads, 10);
    let Err(Error::Refused(problem)) = case.send(&mut case.upload()).0 else {
        panic!("it isn't refused");
    };
    assert_eq!(problem.status, 400);
    assert_eq!(case.requests(), ["POST", "PATCH 0"]);
}

#[test]
fn a_paused_upload_goes_on_from_what_the_service_holds() {
    let (uploads, release) = uploads(MIB).holds("PATCH", 2);
    let case = Case::new("paused", &uploads, 3 * MIB);
    let mut upload = paused(&case, 2);
    release.send(()).unwrap();
    assert_eq!(case.send(&mut upload).0, Ok(arrived(3 * MIB)));
    assert_eq!(
        case.requests(),
        ["HEAD", &format!("PATCH {}", 2 * MIB)],
        "the second piece had arrived, and isn't sent again"
    );
    assert_eq!(uploads.finished(), [bytes(3 * MIB)]);
}

#[test]
fn a_ticket_goes_on_after_a_restart_and_only_with_the_same_bytes() {
    let uploads = uploads(MIB).fails("PATCH", 3, Fault::Refused(400));
    let case = Case::new("ticket", &uploads, 3 * MIB);
    let mut upload = case.upload();
    assert!(case.send(&mut upload).0.is_err());
    let ticket = serde_json::to_string(upload.ticket().unwrap()).unwrap();
    let ticket: native_http::upload::Ticket = serde_json::from_str(&ticket).unwrap();
    drop(upload);
    case.requests();

    let read_only = case
        .service
        .client_with(Access::ReadOnly, ClientOptions::default());
    let held = case.service.wait(read_only.uploaded(&PATH, &ticket));
    assert_eq!(held, Ok(2 * MIB as u64), "asking needs no right to write");
    case.requests();

    let mut other = bytes(3 * MIB);
    other[MIB] ^= 1;
    fs::write(&case.path, &other).unwrap();
    let mut upload = case.upload().resuming(ticket.clone());
    assert_eq!(case.send(&mut upload).0, Err(Error::FileChanged));
    assert!(case.requests().is_empty(), "nothing of it was sent");

    fs::write(&case.path, bytes(3 * MIB)).unwrap();
    let mut upload = case.upload().resuming(ticket);
    assert_eq!(case.send(&mut upload).0, Ok(arrived(3 * MIB)));
    assert_eq!(case.requests(), ["HEAD", &format!("PATCH {}", 2 * MIB)]);
}

#[test]
fn a_cancelled_upload_is_dropped_by_the_service() {
    let (uploads, release) = uploads(MIB).holds("PATCH", 2);
    let case = Case::new("cancel", &uploads, 3 * MIB);
    let mut upload = paused(&case, 2);
    release.send(()).unwrap();
    assert_eq!(case.service.wait(upload.cancel()), Ok(true));
    assert_eq!(case.service.wait(upload.cancel()), Ok(false));
    assert_eq!(uploads.open(), 0);
    assert!(uploads.finished().is_empty());
}

#[test]
fn a_cancel_that_comes_after_the_last_piece_says_that_nothing_was_held() {
    let (uploads, release) = uploads(MIB).holds("PATCH", 1);
    let case = Case::new("late", &uploads, 10);
    let mut upload = paused(&case, 1);
    release.send(()).unwrap();
    assert_eq!(case.service.wait(upload.cancel()), Ok(false));
    assert_eq!(uploads.finished(), [bytes(10)], "it had arrived");
}

#[test]
fn a_cancel_that_fails_can_be_asked_again() {
    let uploads =
        uploads(MIB)
            .fails("PATCH", 1, Fault::Refused(400))
            .fails("DELETE", 1, Fault::Refused(503));
    let case = Case::new("again", &uploads, 10);
    let mut upload = case.upload();
    assert!(case.send(&mut upload).0.is_err());
    assert!(case.service.wait(upload.cancel()).is_err());
    assert_eq!(case.service.wait(upload.cancel()), Ok(true));
    assert_eq!(uploads.open(), 0);
}

#[test]
fn a_file_changed_or_cut_while_it_is_sent_never_arrives() {
    let write = |case: &Case, at: usize| {
        let mut all = fs::read(&case.path).unwrap();
        all[at] ^= 1;
        // Written in place, and not as a new file under the name.
        let file = fs::OpenOptions::new().write(true).open(&case.path).unwrap();
        std::io::Write::write_all(&mut &file, &all).unwrap();
    };
    let changes: [(&str, Change); 4] = [
        (
            "changed-and-dated-back",
            Box::new(move |case| {
                let modified = fs::metadata(&case.path).unwrap().modified().unwrap();
                write(case, 5 * MIB);
                let file = fs::OpenOptions::new().write(true).open(&case.path);
                file.unwrap().set_modified(modified).unwrap();
            }),
        ),
        ("changed-ahead", Box::new(move |case| write(case, 5 * MIB))),
        ("changed-behind", Box::new(move |case| write(case, 10))),
        (
            "cut",
            Box::new(|case| {
                let file = fs::OpenOptions::new().write(true).open(&case.path);
                file.unwrap().set_len(5 * MIB as u64).unwrap();
            }),
        ),
    ];
    for (test, change) in changes {
        let (answer, uploads, _) = changed_by(test, change);
        assert_eq!(answer, Err(Error::FileChanged), "{test}");
        assert!(uploads.finished().is_empty(), "{test}");
    }
}

/// What was picked is sent, whatever has its name later.
#[test]
#[cfg(unix)]
fn a_file_deleted_or_replaced_while_it_is_sent_arrives_as_it_was_picked() {
    let changes: [(&str, Change); 2] = [
        (
            "deleted",
            Box::new(|case| fs::remove_file(&case.path).unwrap()),
        ),
        (
            "replaced",
            Box::new(|case| {
                let other = case.path.with_extension("other");
                fs::write(&other, "other").unwrap();
                fs::rename(&other, &case.path).unwrap();
            }),
        ),
    ];
    for (test, change) in changes {
        let (answer, uploads, length) = changed_by(test, change);
        assert_eq!(answer, Ok(arrived(length as usize)), "{test}");
        assert_eq!(uploads.finished(), [bytes(length as usize)], "{test}");
    }
}

#[test]
fn what_is_not_a_file_cannot_be_opened() {
    let folder = folder("not-a-file");
    let open = |path| runtime().block_on(Source::open(path)).map(|_| ());
    assert!(matches!(open(&folder), Err(Error::File(_))));
    assert!(matches!(open(&folder.join("none")), Err(Error::File(_))));
}

#[test]
fn a_piece_nobody_answers_is_given_up_in_time() {
    // The first piece alone is held back. The last has the time that a busy machine may take to answer.
    let last = Duration::from_secs(30);
    let options = Options {
        patience: Patience {
            piece: Duration::from_millis(50),
            last,
        },
        ..quick()
    };
    let (uploads, _release) = uploads(MIB).holds("PATCH", 1);
    let case = Case::new("silent", &uploads, 2 * MIB);
    let mut upload = case.upload_with(options);
    let began = Instant::now();
    let (answer, told) = case.send(&mut upload);
    assert!(told.contains(&Progress::Waiting(Error::Timeout)));
    assert_eq!(answer, Ok(arrived(2 * MIB)));
    assert!(began.elapsed() < last, "by the last piece's patience");
}

#[test]
fn an_answer_that_makes_no_sense_is_not_believed() {
    type Headers = &'static [(&'static str, &'static str)];
    let cases: [(Headers, Headers); 5] = [
        (&[("Location", "/api/uploads/")], &[]),
        (&[("Location", "/api/uploads/..")], &[]),
        (&[], &[]),
        (&[("Location", "/x/1")], &[("Upload-Offset", "99")]),
        (&[("Location", "http://elsewhere/1")], &[]),
    ];
    for (created, appended) in cases {
        let service = Service::handled(move |request, stream| {
            let is_created = request.line.starts_with("POST");
            let (status, headers) = if is_created {
                (201, created)
            } else {
                (204, appended)
            };
            native_fixture::server::reply(stream, status, headers, b"");
        });
        let path = folder("nonsense").join("a");
        fs::write(&path, bytes(5 * MIB)).unwrap();
        let source = service.wait(Source::open(&path)).unwrap();
        let mut upload = Upload::new(&service.client(), &PATH, (source, "a/b"), quick()).unwrap();
        let answer: Result<(), Error> = service.wait(upload.send(|_| {}));
        assert!(matches!(answer, Err(Error::Decode { .. })), "{created:?}");
        // Whatever address it was given, the client asked only the service it was made for.
        let lines: Vec<String> = service.arrived().into_iter().map(|it| it.line).collect();
        assert!(
            lines.iter().all(|it| it.contains(" /api/uploads")),
            "{lines:?}"
        );
    }
}
