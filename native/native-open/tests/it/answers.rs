//! What an ask comes to.

use crate::files::Folder;
use native_fixture::desktop::{BOUND, Desktop};
use native_open::opener::{Answer, Opener};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};

const PDF: &[u8] = b"%PDF-1.7 a page";

#[test]
fn the_portal_is_given_the_file_to_read_and_each_answer_is_told() {
    let folder = Folder::new("answers");
    let file = folder.file("a.pdf", PDF);
    let failed = Answer::Failed("The desktop's portal couldn't open it.".to_owned());
    let codes = [(0, Answer::Opened), (1, Answer::Dismissed), (2, failed)];
    for (code, answer) in codes {
        let desktop = Desktop::new(true);
        let (tell, told) = mpsc::channel();
        let opener = Opener::over(&desktop.address);
        let _opening = opener.open(&file, "application/pdf", move |it| _ = tell.send(it));
        let asked = desktop.asked.recv_timeout(BOUND).unwrap();
        assert_eq!((&*asked.bytes, &*asked.window), (PDF, ""));
        assert!(!asked.is_writable);
        assert_eq!(
            told.try_recv().ok(),
            None,
            "nothing is told before the portal answers"
        );
        desktop.answer(&asked.request, code);
        assert_eq!(told.recv_timeout(BOUND), Ok(answer), "{code}");
        assert_eq!(
            told.recv_timeout(BOUND),
            Err(RecvTimeoutError::Disconnected)
        );
    }
}

#[test]
fn a_desktop_without_a_portal_says_what_to_install() {
    let folder = Folder::new("none");
    let file = folder.file("a.pdf", PDF);
    let desktop = Desktop::new(false);
    let nobody = format!("unix:path={}", folder.0.join("nobody").display());
    for address in [&*desktop.address, &nobody, "no address"] {
        let (tell, told) = mpsc::channel();
        let opener = Opener::over(address);
        let _opening = opener.open(&file, "application/pdf", move |it| _ = tell.send(it));
        let told = told.recv_timeout(BOUND).unwrap();
        let Answer::Unable(why) = told else {
            panic!("{address}: {told:?}");
        };
        assert!(
            why.contains("install xdg-desktop-portal"),
            "{address}: {why}"
        );
    }
}

#[test]
fn an_ask_that_is_let_go_of_tells_nothing() {
    let folder = Folder::new("dropped");
    let file = folder.file("a.pdf", PDF);
    let desktop = Desktop::new(true);
    let (tell, told) = mpsc::channel();
    let opener = Opener::over(&desktop.address);
    let opening = opener.open(&file, "application/pdf", move |it| _ = tell.send(it));
    desktop.asked.recv_timeout(BOUND).unwrap();
    drop(opening);
    assert_eq!(
        told.recv_timeout(BOUND),
        Err(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn what_is_no_file_or_is_gone_reaches_nobody() {
    let folder = Folder::new("gone");
    let desktop = Desktop::new(true);
    std::fs::create_dir(folder.0.join("b.pdf")).unwrap();
    let opener = Opener::over(&desktop.address);
    let ask = |path: &Path| {
        let (tell, told) = mpsc::channel();
        let _opening = opener.open(path, "application/pdf", move |it| _ = tell.send(it));
        told.recv_timeout(BOUND).unwrap()
    };
    assert_eq!(ask(&folder.0.join("b.pdf")), Answer::Refused);
    let gone = ask(&folder.0.join("a.pdf"));
    assert!(matches!(gone, Answer::Failed(_)), "{gone:?}");
    assert!(!desktop.was_reached());
}

/// It says the reason alone: who shows it says that nothing was opened.
#[test]
fn a_portal_that_goes_while_it_asks_ends_it_with_the_reason() {
    let folder = Folder::new("gone");
    let file = folder.file("a.pdf", PDF);
    let desktop = Desktop::new(true);
    let (tell, told) = mpsc::channel();
    let opener = Opener::over(&desktop.address);
    let _opening = opener.open(&file, "application/pdf", move |it| _ = tell.send(it));
    desktop.asked.recv_timeout(BOUND).unwrap();
    desktop.end_portal();
    let gone = Answer::Failed("The desktop's portal is gone.".to_owned());
    assert_eq!(told.recv_timeout(BOUND), Ok(gone));
}
