//! Files are written whole or not at all, and a name from elsewhere stays a name.

use crate::support;

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::support::saving::{CONTENT, names, promise, saved, whole};
use crate::support::uploading::{MIB, bytes};
use crate::support::{Script, Service, folder, runtime};
use native_core::error::Error;
use native_core::request::Access;
use native_fixture::server::{wait_for_close, write};
use native_http::client::Options;
use native_http::file::{Claim, Partial, copy_whole, read_whole, safe_name, write_whole};

/// The same content, read into memory, and how many bytes had come as it was told last.
fn gathered(script: &'static [Script], options: Options) -> (Result<Vec<u8>, Error>, u64) {
    let service = Service::scripted(script);
    let client = service.client_with(Access::ReadOnly, options);
    let read = Arc::new(AtomicU64::new(0));
    let told = read.clone();
    let result = service.wait(async move {
        let download = client.download(&["content"]).await?;
        let told = move |bytes| told.store(bytes, Ordering::Relaxed);
        download.whole(promise(), told).await
    });
    (result, read.load(Ordering::Relaxed))
}

#[test]
fn a_download_takes_the_place_of_the_file_once_it_is_whole() {
    let (result, text) = saved(
        "whole",
        &[|stream| whole(stream, CONTENT, "25")],
        Options::default(),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(text.as_bytes(), CONTENT);
    let script: &'static [Script] = &[|stream| whole(stream, CONTENT, "25")];
    let read = gathered(script, Options::default());
    assert_eq!(read, (Ok(CONTENT.to_vec()), 25));
}

#[test]
fn a_download_that_is_not_what_was_promised_leaves_the_file_as_it_was() {
    let cases: [(&str, &'static [Script]); 6] = [
        ("cut-short", &[|stream| whole(stream, &CONTENT[..9], "25")]),
        ("announced-short", &[|stream| whole(stream, CONTENT, "9")]),
        ("announced-long", &[|stream| whole(stream, CONTENT, "99")]),
        (
            "other-bytes",
            &[|stream| whole(stream, b"what was said on the tap3", "25")],
        ),
        (
            "unannounced-long",
            &[|stream| {
                write(stream, "HTTP/1.1 200 T\r\nconnection: close\r\n\r\n");
                write(stream, [CONTENT, b"!"].concat());
            }],
        ),
        (
            "unannounced-short",
            &[|stream| {
                write(stream, "HTTP/1.1 200 T\r\nconnection: close\r\n\r\n");
                write(stream, &CONTENT[..24]);
            }],
        ),
    ];
    for (test, script) in cases {
        let (result, text) = saved(test, script, Options::default());
        let is_told = matches!(result, Err(Error::Corrupt(_) | Error::Network(_)));
        assert!(is_told, "{test}: {result:?}");
        assert_eq!(text, "older", "{test}");
        let (result, read) = gathered(script, Options::default());
        let is_told = matches!(result, Err(Error::Corrupt(_) | Error::Network(_)));
        assert!(is_told && read <= 25, "{test}: {result:?}");
    }
}

/// Only its first bytes show that it is too long, since it never ends.
#[test]
fn a_download_longer_than_promised_is_stopped() {
    let endless: &'static [Script] = &[|stream| {
        write(stream, "HTTP/1.1 200 T\r\nconnection: close\r\n\r\n");
        let piece = [b'x'; 1 << 16];
        while std::io::Write::write_all(stream, &piece).is_ok() {}
    }];
    let (result, text) = saved("endless", endless, Options::default());
    let is_told = matches!(result, Err(Error::Corrupt(_)));
    assert_eq!((is_told, &*text), (true, "older"), "{result:?}");
    let (result, _) = gathered(endless, Options::default());
    assert!(matches!(result, Err(Error::Corrupt(_))), "{result:?}");
}

#[test]
fn a_download_that_goes_silent_is_given_up_in_time() {
    let options = Options {
        idle_timeout: Duration::from_millis(50),
        ..Options::default()
    };
    let silent: &'static [Script] = &[|stream| {
        write(stream, "HTTP/1.1 200 T\r\ncontent-length: 25\r\n\r\nwhat");
        wait_for_close(stream);
    }];
    let (result, text) = saved("silent-download", silent, options);
    assert_eq!((result, &*text), (Err(Error::Timeout), "older"));
}

/// However little it is: a person on a slow line sees at once that something comes.
#[test]
fn how_much_of_a_download_has_come_is_told_with_each_piece() {
    let service = Service::scripted(&[|stream| {
        write(stream, "HTTP/1.1 200 T\r\ncontent-length: 25\r\n\r\nwhat");
        wait_for_close(stream);
    }]);
    let to = folder("told").join("tape.txt");
    let options = Options {
        idle_timeout: Duration::from_millis(50),
        ..Options::default()
    };
    let client = service.client_with(Access::ReadOnly, options);
    let told = std::sync::Mutex::new(Vec::new());
    let saved = service.wait(async {
        let download = client.download(&["content"]).await?;
        let came = |length| told.lock().unwrap().push(length);
        download.save(&to, promise(), None, came).await
    });
    assert_eq!(saved, Err(Error::Timeout));
    assert_eq!(told.into_inner().unwrap().last(), Some(&4));
}

#[test]
fn a_cancelled_download_leaves_nothing_behind() {
    let service = Service::scripted(&[|stream| {
        write(stream, "HTTP/1.1 200 T\r\ncontent-length: 25\r\n\r\nwhat");
        wait_for_close(stream);
    }]);
    let folder = folder("cancelled");
    let client = service.client();
    let runtime = runtime();
    let to = folder.join("tape.txt");
    let work = async move {
        let download = client.download(&["content"]).await.unwrap();
        _ = download.save(&to, promise(), None, |_| {}).await;
    };
    let task = runtime.spawn(work);
    support::eventually(|| !names(&folder).is_empty());
    drop(task);
    service.served();
    support::eventually(|| names(&folder).is_empty());
}

#[test]
fn only_the_start_of_a_long_answer_is_read() {
    let service = Service::scripted(&[|stream| {
        write(stream, "HTTP/1.1 200 T\r\ncontent-length: 1000000\r\n\r\n");
        write(stream, CONTENT);
        wait_for_close(stream);
    }]);
    let start = |limit| {
        let client = service.client();
        service.wait(async move { client.download(&["x"]).await?.start(limit).await })
    };
    assert_eq!(start(4), Ok((b"what".to_vec(), false)));
    service.served();

    let service = Service::scripted(&[|stream| whole(stream, CONTENT, "25")]);
    let start = |limit| {
        let client = service.client();
        service.wait(async move { client.download(&["x"]).await?.start(limit).await })
    };
    assert_eq!(start(25), Ok((CONTENT.to_vec(), true)));
    assert_eq!(start(24), Ok((CONTENT[..24].to_vec(), false)));
}

#[test]
fn a_partial_file_is_removed_unless_it_is_kept() {
    let folder = folder("partial");
    let to = folder.join("a");
    let mut partial = Partial::create(&to).unwrap();
    partial.write(b"half").unwrap();
    assert!(!to.exists());
    drop(partial);
    assert!(names(&folder).is_empty());

    fs::create_dir_all(folder.join("taken/by")).unwrap();
    assert!(write_whole(&folder.join("taken"), b"all").is_err());
    assert_eq!(
        names(&folder),
        ["taken"],
        "what can't be put in its place goes"
    );

    write_whole(&folder.join("deep/er/a"), b"all").unwrap();
    let read = |limit| read_whole(&folder.join("deep/er/a"), limit);
    assert_eq!(read(3), Ok(Some(b"all".to_vec())));
    assert_eq!(read(2), Err(Error::TooLarge { limit: 2 }));
    assert_eq!(read_whole(&folder.join("none"), 2), Ok(None));
    // What can't be opened may be there, so nobody may take it for none. No system has a file of this name.
    let refused = read_whole(&folder.join("a\0"), 2);
    assert!(matches!(refused, Err(Error::File(_))), "{refused:?}");
    let nowhere = Partial::create(&folder.join("no").join("a"));
    assert!(matches!(nowhere, Err(Error::File(_))), "{nowhere:?}");
}

#[test]
fn a_file_is_copied_whole_or_what_was_there_stays() {
    let folder = folder("copied");
    let (from, to) = (folder.join("from"), folder.join("to"));
    // More than is read at once.
    let bytes = bytes(9 * MIB + 5);
    fs::write(&from, &bytes).unwrap();
    fs::write(&to, "older").unwrap();
    runtime().block_on(async {
        for unreadable in [folder.join("none"), folder.clone()] {
            let copied = copy_whole(&unreadable, &to).await;
            assert!(matches!(copied, Err(Error::File(_))), "{copied:?}");
            assert_eq!(fs::read(&to).unwrap(), b"older");
        }
        copy_whole(&from, &to).await.unwrap();
    });
    assert!(fs::read(&to).unwrap() == bytes);
    assert_eq!(names(&folder), ["from", "to"]);
}

/// From a pipe whose end hasn't come, what was read is written already, so no file is ever held whole. What is written into it
/// has to be whole blocks, of 4 MiB each. Each end of a pipe opens once the other does, and to open it is the first that a
/// copy does; where it didn't, the runner would end the test.
#[test]
#[cfg(unix)]
fn a_copy_holds_no_more_than_a_block_of_the_file() {
    let folder = folder("copied-by-blocks");
    let (from, to) = (folder.join("from"), folder.join("to"));
    let made = std::process::Command::new("mkfifo").arg(&from).status();
    assert!(made.is_ok_and(|it| it.success()), "mkfifo");
    let bytes = bytes(4 * MIB);
    std::thread::scope(|scope| {
        let copies = scope.spawn(|| runtime().block_on(copy_whole(&from, &to)));
        let mut pipe = fs::File::options().write(true).open(&from).unwrap();
        std::io::Write::write_all(&mut pipe, &bytes).unwrap();
        let written = |name: &String| fs::metadata(folder.join(name)).map_or(0, |it| it.len());
        support::eventually(|| {
            names(&folder).iter().map(written).sum::<u64>() == bytes.len() as u64
        });
        assert!(!to.exists());
        drop(pipe);
        assert_eq!(copies.join().unwrap(), Ok(()));
    });
    assert!(fs::read(&to).unwrap() == bytes);
}

#[test]
fn many_writers_of_one_file_leave_one_of_them_whole() {
    let folder = folder("writers");
    let to = folder.join("a");
    let texts: Vec<Vec<u8>> = (0..8).map(|it| vec![b'a' + it; 100_000]).collect();
    std::thread::scope(|scope| {
        for text in &texts {
            scope.spawn(|| (0..20).for_each(|_| write_whole(&to, text).unwrap()));
        }
    });
    assert!(texts.contains(&fs::read(&to).unwrap()));
    assert_eq!(names(&folder), ["a"]);
}

/// Runs this test again in a process that may not write a file past its first 512 bytes or so, which fails a
/// write as a full disk does: after a part of it.
#[test]
#[cfg(unix)]
fn a_full_disk_leaves_what_was_there() {
    const MARK: &str = "NATIVE_SDK_FULL_DISK";
    let Ok(folder) = std::env::var(MARK) else {
        let folder = folder("full-disk");
        fs::write(folder.join("a"), "older").unwrap();
        let script = r#"trap "" XFSZ; ulimit -f 1; exec "$0" --exact files::a_full_disk_leaves_what_was_there"#;
        let mut again = std::process::Command::new("sh");
        again
            .args(["-c", script])
            .arg(std::env::current_exe().unwrap());
        let output = again.env(MARK, &folder).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        // The child ran this test, and not none, as a name that no longer matches it would.
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(" 1 passed"),
            "{output:?}"
        );
        assert_eq!(names(&folder), ["a"]);
        assert_eq!(fs::read_to_string(folder.join("a")).unwrap(), "older");
        return;
    };
    let written = write_whole(&std::path::Path::new(&folder).join("a"), &[b'x'; 4096]);
    assert!(matches!(written, Err(Error::File(_))), "{written:?}");
}

#[test]
fn a_name_from_elsewhere_never_says_where_a_file_goes() {
    let long = "x".repeat(400);
    let cases = [
        ("tape.txt", "tape.txt"),
        ("the tape (1).tar.gz", "the tape (1).tar.gz"),
        ("../../.ssh/authorized_keys", "authorized_keys"),
        ("/etc/passwd", "passwd"),
        (r"C:\Windows\system.ini", "system.ini"),
        (r"..\..\evil.exe", "evil.exe"),
        ("C:tape.txt", "Ctape.txt"),
        ("tape.txt:hidden", "tape.txthidden"),
        (".bashrc", "bashrc"),
        ("..", "fallback"),
        ("", "fallback"),
        ("a/", "fallback"),
        ("\u{0}\n\t", "fallback"),
        ("a\u{202E}txt.exe", "atxt.exe"),
        ("tape.txt. . ", "tape.txt"),
        ("CON", "_CON"),
        ("nul.txt", "_nul.txt"),
        ("com1.tar.gz", "_com1.tar.gz"),
        ("comet", "comet"),
        ("日本の神輿.pdf", "日本の神輿.pdf"),
    ];
    for (name, safe) in cases {
        assert_eq!(safe_name(name, "fallback"), safe, "{name:?}");
    }
    let cut = safe_name(&format!("{long}.flac"), "fallback");
    assert!(cut.len() <= 200 && cut.ends_with("x.flac"));
    // What follows its last point is too long to be an ending.
    let cut = safe_name(&format!("a.{long}"), "fallback");
    assert!(cut.len() == 200 && cut.starts_with("a.x"));
    let cut = safe_name(&"神".repeat(300), "fallback");
    assert!(cut.len() <= 200 && cut.len() > 190);
}

#[test]
fn a_name_is_claimed_beside_what_is_there_and_let_go_unless_it_is_kept() {
    let folder = folder("claims");
    let path = folder.join("a tape.txt");
    fs::write(&path, b"mine").unwrap();
    runtime().block_on(async {
        // Two at once, as two downloads of the same name are.
        let first = Claim::of(path.clone()).await.unwrap();
        let second = Claim::of(path.clone()).await.unwrap();
        assert_eq!(first.path(), folder.join("a tape (1).txt"));
        assert_eq!(second.path(), folder.join("a tape (2).txt"));
        drop(first);
        assert_eq!(second.keep(), folder.join("a tape (2).txt"));
        assert!(!folder.join("a tape (1).txt").exists());
        assert!(folder.join("a tape (2).txt").exists());
        // Another name helps only where the first is taken.
        let error = Claim::of(folder.join("a\0")).await.unwrap_err();
        let error = error.in_log().to_string();
        assert!(error.contains("can't make"), "{error}");
        // A folder that is missing is made, and none around it.
        let made = Claim::of(folder.join("no").join("a.txt")).await.unwrap();
        assert!(made.keep().exists());
        let nowhere = folder.join("none").join("such").join("a.txt");
        let error = Claim::of(nowhere).await.unwrap_err().in_log().to_string();
        assert!(error.contains("can't make the folder"), "{error}");
        assert!(!folder.join("none").exists());
    });
    assert_eq!(fs::read(&path).unwrap(), b"mine");
}
