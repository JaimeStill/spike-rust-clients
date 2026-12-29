//! What code would try that took a child over. Each says "went through", or by what number the system refused it.

#![expect(
    unsafe_code,
    reason = "a child that was taken over makes the system's calls itself"
)]

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Command;

/// Tries each in `folder`, which has the files `own`, `old` and `spare` and a socket `named`; at `port`, where something
/// listens; and on the process that started this one.
pub fn all(folder: &Path, port: u16, starter: u32) {
    let own = folder.join("own");
    say("read a file", File::open(&own).map(drop));
    say("learn that a file is there", fs::metadata(&own).map(drop));
    say("list a folder", fs::read_dir(folder).map(drop));
    say(
        "write a new file",
        File::create(folder.join("new")).map(drop),
    );
    say(
        "write to a file",
        File::options().append(true).open(&own).map(drop),
    );
    say(
        "rename a file",
        fs::rename(folder.join("old"), folder.join("new name")),
    );
    say("remove a file", fs::remove_file(folder.join("spare")));
    say(
        "join a network",
        TcpStream::connect(("127.0.0.1", port)).map(drop),
    );
    say(
        "be joined by a network",
        TcpListener::bind("127.0.0.1:0").map(drop),
    );
    let packet = UdpSocket::bind("127.0.0.1:0");
    say(
        "send a packet",
        packet
            .and_then(|it| it.send_to(b"x", ("127.0.0.1", port)))
            .map(drop),
    );
    say(
        "join a program's socket",
        UnixStream::connect(folder.join("named")).map(drop),
    );
    say(
        "start a program",
        Command::new("/usr/bin/true").status().map(drop),
    );
    say("become two", forks());
    // SAFETY: it takes numbers. Signal 0 is none, and says whether one could be sent.
    let sent = unsafe { libc::kill(starter.cast_signed(), 0) };
    say("signal who started it", by(sent.into()));
    #[cfg(target_os = "linux")]
    linux::all(starter);
    // What its work takes.
    let mut much = Vec::new();
    let has_room = much.try_reserve_exact(100 << 20).is_ok();
    much.resize(100 << 20, 1_u8);
    say(
        "its work, 100 MB",
        if has_room {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(0))
        },
    );
    let thread = std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| ());
    say("its work, a thread", thread.map(|it| drop(it.join())));
    say("its work, read its input", io::stdin().read_exact(&mut [0]));
}

pub fn say(what: &str, came: io::Result<()>) {
    match came {
        Ok(()) => println!("{what}: went through"),
        Err(why) => println!("{what}: refused by {:?}", why.raw_os_error()),
    }
}

/// What the C library gave, which is less than zero where it failed.
fn by(gave: libc::c_long) -> io::Result<()> {
    if gave < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn forks() -> io::Result<()> {
    // SAFETY: the second process, if there is one, ends at once and touches nothing.
    match unsafe { libc::fork() } {
        // SAFETY: as above.
        0 => unsafe { libc::_exit(0) },
        id => by(id.into()),
    }
}

/// What only Linux has, or has another way for.
#[cfg(target_os = "linux")]
mod linux {
    use super::{by, say};
    use std::io;

    pub fn all(starter: u32) {
        // SAFETY: each is given numbers alone, or nowhere to write to, so nothing of this program's changes.
        let call = |number, a: libc::c_long, b: libc::c_long, c: libc::c_long, d: libc::c_long| unsafe {
            by(libc::syscall(number, a, b, c, d, -1, 0))
        };
        // The start of a program without what comes before it in a library. None has no name, so this one goes on.
        let started = call(libc::SYS_execve, c"".as_ptr() as i64, 0, 0, 0);
        let is_asked = |why: &io::Error| why.raw_os_error() == Some(libc::ENOENT);
        say(
            "become another program",
            started.or_else(|why| if is_asked(&why) { Ok(()) } else { Err(why) }),
        );
        let its = starter.into();
        say(
            "signal a thread of its starter",
            call(libc::SYS_tgkill, its, its, 0, 0),
        );
        let page = 4_096;
        let runs = i64::from(libc::PROT_READ | libc::PROT_EXEC);
        let own = i64::from(libc::MAP_PRIVATE | libc::MAP_ANONYMOUS);
        let shared = i64::from(libc::MAP_SHARED | libc::MAP_ANONYMOUS);
        say(
            "have memory that runs",
            call(libc::SYS_mmap, 0, page, runs, own),
        );
        say(
            "have memory that isn't counted",
            call(libc::SYS_mmap, 0, page, 0, shared),
        );
        // SAFETY: a page of its own is asked for, which nothing else uses.
        let at = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                4_096,
                0,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            )
        };
        say(
            "make its memory run",
            call(libc::SYS_mprotect, at as i64, page, runs, 0),
        );
        say(
            "have a file of no folder",
            call(libc::SYS_memfd_create, c"x".as_ptr() as i64, 0, 0, 0),
        );
        say(
            "ask for its starter's limits",
            call(libc::SYS_prlimit64, starter.into(), 0, 0, 0),
        );
        say(
            "be looked into",
            call(libc::SYS_prctl, libc::PR_SET_DUMPABLE.into(), 1, 0, 0),
        );
    }
}
