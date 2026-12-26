//! What the kernel is asked to hold this program to, before it loads anything that reads the file: Landlock for the files,
//! and a list of system calls for the rest.

use std::collections::BTreeMap;
use std::os::fd::AsFd;

use landlock::{
    ABI, Access as _, AccessFs, AccessNet, CompatLevel, Compatible as _, PathBeneath, Ruleset,
    RulesetAttr as _, RulesetCreatedAttr as _, RulesetError, RulesetStatus, Scope,
    path_beneath_rules,
};
use rustix::process::{Resource, Rlimit, setrlimit};
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, apply_filter,
};

/// The most memory, in bytes: 1 GB. H.264 of 1080p by FFmpeg takes 220 MB.
const HEAVIEST: u64 = 1 << 30;

/// Limits the memory that it may ask for, and leaves no copy of it on the disk if it fails.
pub fn memory() -> bool {
    let limit = |to| Rlimit {
        current: Some(to),
        maximum: Some(to),
    };
    // Not the address space, of which each thread takes much and uses little.
    setrlimit(Resource::Data, limit(HEAVIEST)).is_ok()
        && setrlimit(Resource::Core, limit(0)).is_ok()
}

/// Confines the thread that calls this, and all that it starts, to what decoding `file` takes. `false` where the kernel
/// doesn't.
pub fn confine(file: impl AsFd) -> bool {
    files(file).unwrap_or(false) && calls().is_some()
}

fn files(file: impl AsFd) -> Result<bool, RulesetError> {
    // The first is asked for without fail. What came later is held where the kernel knows it: the calls below hold most of
    // that too.
    let latest = ABI::V6;
    let ruleset = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(ABI::V1))?
        .set_compatibility(CompatLevel::BestEffort)
        .handle_access(AccessFs::from_all(latest))?
        .handle_access(AccessNet::from_all(latest))?
        .scope(Scope::from_all(latest))?;
    let read = AccessFs::from_read(latest);
    let status = ruleset
        .create()?
        .add_rules(path_beneath_rules(["/usr"], read))?
        .add_rules(path_beneath_rules(["/etc/ld.so.cache"], AccessFs::ReadFile))?
        .add_rule(PathBeneath::new(file, AccessFs::ReadFile))?
        .restrict_self()?;
    Ok(status.ruleset != RulesetStatus::NotEnforced && status.no_new_privs)
}

/// What decoding calls, with whatever it gives. [`given`] has the calls that are let through for some of it alone. All else is
/// answered with "not allowed", so that a library that only tries goes on: among it are `execve`, `connect`, `socket`,
/// `ptrace`, `kill` and `ioctl`. `docs/decisions/0012-media.md` says which of these were seen, and what each leaves open.
const CALLS: &[libc::c_long] = &[
    // Memory. A decoder's own tables of machine code are made by `mmap` and `mprotect` too, and so is a library's code.
    libc::SYS_brk,
    libc::SYS_madvise,
    libc::SYS_mprotect,
    libc::SYS_mremap,
    libc::SYS_munmap,
    // The file, the libraries and what the system says of itself, each held by Landlock to where it lies.
    libc::SYS_close,
    libc::SYS_faccessat,
    libc::SYS_faccessat2,
    libc::SYS_fstat,
    libc::SYS_lseek,
    libc::SYS_newfstatat,
    libc::SYS_openat,
    libc::SYS_pread64,
    libc::SYS_read,
    libc::SYS_readlinkat,
    libc::SYS_statx,
    // The socket to the program that started it, and `/dev/null`.
    libc::SYS_recvfrom,
    libc::SYS_write,
    libc::SYS_writev,
    // Threads. The filter can't look into what `clone3` is given, so that is answered as by a kernel without it, and the C
    // library then takes `clone`.
    libc::SYS_clone3,
    libc::SYS_exit,
    libc::SYS_exit_group,
    libc::SYS_futex,
    libc::SYS_gettid,
    libc::SYS_rseq,
    libc::SYS_sched_getaffinity,
    libc::SYS_sched_yield,
    libc::SYS_set_robust_list,
    // GStreamer's and GLib's waking of one thread by another: which of these, is by their version.
    libc::SYS_eventfd2,
    libc::SYS_pipe2,
    libc::SYS_ppoll,
    // The time, and waiting for it.
    libc::SYS_clock_getres,
    libc::SYS_clock_gettime,
    libc::SYS_clock_nanosleep,
    libc::SYS_nanosleep,
    libc::SYS_restart_syscall,
    // Signals: a library asks which are handled, and Rust sees by one that a stack is full.
    libc::SYS_rt_sigaction,
    libc::SYS_rt_sigprocmask,
    libc::SYS_rt_sigreturn,
    libc::SYS_sigaltstack,
    // What a library asks of the machine: a thread's name, chance for a table's keys, the processor and the memory.
    libc::SYS_getpid,
    libc::SYS_getrandom,
    libc::SYS_sysinfo,
    libc::SYS_uname,
    // The same, as older libraries of an x86 call it.
    #[cfg(target_arch = "x86_64")]
    libc::SYS_open,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_poll,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_readlink,
    #[cfg(target_arch = "x86_64")]
    libc::SYS_stat,
];

/// The calls that are let through for some of what they are given. Each rule of a call is enough, and holds where all its
/// conditions do. The filter sees numbers, and never what an address points to.
fn given() -> Option<Vec<(libc::c_long, Vec<SeccompRule>)>> {
    let bits = |it: libc::c_int| u64::from(it.unsigned_abs());
    let of = |index, long, by, to| SeccompCondition::new(index, long, by, to).ok();
    let is = |index, to| of(index, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, to);
    let has = |index, mask, to| {
        let by = SeccompCmpOp::MaskedEq(bits(mask));
        of(index, SeccompCmpArgLen::Dword, by, bits(to))
    };
    let rule = |conditions| SeccompRule::new(conditions).ok();
    let command = |it| rule(vec![is(1, bits(it))?]);
    let own = u64::from(std::process::id());
    Some(vec![
        (
            libc::SYS_fcntl,
            vec![
                command(libc::F_GETFD)?,
                command(libc::F_SETFD)?,
                command(libc::F_GETFL)?,
                command(libc::F_DUPFD_CLOEXEC)?,
                // No signal is asked for when a socket has something to read.
                rule(vec![is(1, bits(libc::F_SETFL))?, has(2, libc::O_ASYNC, 0)?])?,
            ],
        ),
        // Of a file, or its own: what is shared and of no file isn't counted by the limit of memory.
        (
            libc::SYS_mmap,
            vec![
                rule(vec![has(3, libc::MAP_ANONYMOUS, 0)?])?,
                rule(vec![has(3, libc::MAP_TYPE, libc::MAP_PRIVATE)?])?,
            ],
        ),
        // To who is joined to the socket, and to none by an address.
        (
            libc::SYS_sendto,
            vec![rule(vec![of(
                4,
                SeccompCmpArgLen::Qword,
                SeccompCmpOp::Eq,
                0,
            )?])?],
        ),
        // Of streams: one of packets can send to any socket that has a name. Its kind has flags beside it.
        (
            libc::SYS_socketpair,
            vec![rule(vec![
                is(0, bits(libc::AF_UNIX))?,
                has(1, 0xF, libc::SOCK_STREAM)?,
            ])?],
        ),
        // The name of a thread.
        (
            libc::SYS_prctl,
            vec![rule(vec![is(0, bits(libc::PR_SET_NAME))?])?],
        ),
        // A thread, and never a process.
        (
            libc::SYS_clone,
            vec![rule(vec![has(0, libc::CLONE_THREAD, libc::CLONE_THREAD)?])?],
        ),
        // The first says which process is meant: this one, by its number or, for its limits, by zero.
        (libc::SYS_tgkill, vec![rule(vec![is(0, own)?])?]),
        (
            libc::SYS_prlimit64,
            vec![rule(vec![is(0, own)?])?, rule(vec![is(0, 0)?])?],
        ),
    ])
}

fn calls() -> Option<()> {
    let mut rules: BTreeMap<_, _> = CALLS.iter().map(|&call| (call, vec![])).collect();
    rules.extend(given()?);
    let not_allowed = SeccompAction::Errno(libc::EPERM.unsigned_abs());
    let not_there = SeccompAction::Errno(libc::ENOSYS.unsigned_abs());
    // Both hold, and the one that refuses counts.
    filter(
        [(libc::SYS_clone3, vec![])].into(),
        SeccompAction::Allow,
        not_there,
    )?;
    filter(rules, not_allowed, SeccompAction::Allow)
}

fn filter(
    rules: BTreeMap<libc::c_long, Vec<SeccompRule>>,
    others: SeccompAction,
    these: SeccompAction,
) -> Option<()> {
    let arch = std::env::consts::ARCH.try_into().ok()?;
    let filter = SeccompFilter::new(rules, others, these, arch).ok()?;
    let program: BpfProgram = filter.try_into().ok()?;
    apply_filter(&program).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails where one does")]
mod tests {
    use std::fs::File;
    use std::io::{ErrorKind, Write as _};
    use std::net::{TcpListener, TcpStream, UdpSocket};
    use std::os::fd::AsRawFd as _;
    use std::os::unix::net::{UnixDatagram, UnixStream};
    use std::os::unix::process::ExitStatusExt as _;
    use std::path::Path;
    use std::process::Command;

    use super::*;

    /// Tries all this, and gives the names of what went through.
    fn tried(own: &Path, port: u16) -> Vec<&'static str> {
        let new = own.with_extension("new");
        let is_let = |tried: std::io::Result<()>| match tried {
            Ok(()) => true,
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::PermissionDenied, "{error}");
                false
            }
        };
        let write = || File::options().append(true).open(own).map(drop);
        let tries: [(&str, std::io::Result<()>); 9] = [
            ("a file of a person's", File::open(own).map(drop)),
            (
                "the names of the users",
                File::open("/etc/passwd").map(drop),
            ),
            (
                "another process",
                File::open("/proc/self/environ").map(drop),
            ),
            ("a new file", File::create(&new).map(drop)),
            ("a file's end", write()),
            ("a file gone", std::fs::remove_file(own)),
            (
                "a network",
                TcpStream::connect(("127.0.0.1", port)).map(drop),
            ),
            ("a packet", UdpSocket::bind("127.0.0.1:0").map(drop)),
            (
                "a program",
                Command::new("/usr/bin/true").status().map(drop),
            ),
        ];
        let went = tries
            .into_iter()
            .filter_map(|(name, it)| is_let(it).then_some(name));
        went.collect()
    }

    #[expect(unsafe_code, reason = "only the C library forks without a program")]
    fn forks() -> bool {
        // SAFETY: the second process, if there is one, ends at once and touches nothing.
        match unsafe { libc::fork() } {
            // SAFETY: as above.
            0 => unsafe { libc::_exit(0) },
            number => number > 0,
        }
    }

    /// The thread is confined, and with it only what it starts: so each test may be.
    #[test]
    fn it_reads_its_file_and_the_systems_libraries_and_nothing_else() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&folder).unwrap();
        let own = folder.join(format!("{}-confined", std::process::id()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::fs::write(&own, "x").unwrap();
        assert_eq!(tried(&own, port).len(), 9, "each goes through before");
        std::fs::write(&own, "x").unwrap();
        let parent = rustix::process::getppid().unwrap();
        let file = File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
        assert!(confine(&file));
        assert_eq!(tried(&own, port), Vec::<&str>::new());
        // By its number, as GStreamer opens it, and what lies in the system.
        let number = std::os::fd::AsRawFd::as_raw_fd(&file);
        File::open(format!("/proc/self/fd/{number}")).unwrap();
        File::open("/usr/bin/true").unwrap();
        UnixStream::pair().unwrap();
        // Threads go on, and no process of its own.
        assert!(std::thread::spawn(|| true).join().unwrap());
        assert!(!forks());
        assert!(rustix::process::kill_process(parent, rustix::process::Signal::CONT).is_err());
    }

    #[test]
    fn its_memory_ends_at_a_gigabyte() {
        assert!(memory());
        let mut much: Vec<u8> = Vec::new();
        assert!(much.try_reserve_exact(1 << 29).is_ok());
        assert!(Vec::<u8>::new().try_reserve_exact(1 << 30).is_err());
    }

    /// Asks for a signal of one's choice. The C library's crate names it for other systems.
    const F_SETSIG: i32 = 10;

    /// Makes a call as code would that took this program over, and gives whether the list refused it.
    #[expect(unsafe_code, reason = "no library of ours gives these calls")]
    fn is_refused(number: libc::c_long, given: [libc::c_long; 6]) -> bool {
        let [a, b, c, d, e, f] = given;
        // SAFETY: each test gives numbers alone, by which nothing of this program's is written to.
        let done = unsafe { libc::syscall(number, a, b, c, d, e, f) };
        done == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    /// Does this in a thread that is held by the list of calls alone, as by a kernel whose Landlock is of its first version.
    fn held<T: Send>(does: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|threads| {
            let held = threads.spawn(|| {
                calls().unwrap();
                does()
            });
            held.join().unwrap()
        })
    }

    /// Asks that this process be sent a signal when a socket has something to read, and gives it something. Says which of
    /// the three was refused.
    fn signals(process: u32) -> [bool; 3] {
        let (by, mut writes) = UnixStream::pair().unwrap();
        let set = |what: i32, to: i32| {
            let given = [by.as_raw_fd().into(), what.into(), to.into(), 0, 0, 0];
            is_refused(libc::SYS_fcntl, given)
        };
        let refused = [
            set(libc::F_SETOWN, process.cast_signed()),
            set(F_SETSIG, libc::SIGTERM),
            set(libc::F_SETFL, libc::O_ASYNC),
        ];
        writes.write_all(b"x").unwrap();
        refused
    }

    #[test]
    fn a_socket_of_its_own_sends_no_other_process_a_signal() {
        let mut other = Command::new("/usr/bin/sleep").arg("60").spawn().unwrap();
        let refused = held(|| signals(other.id()));
        let ended = other.try_wait().unwrap();
        // Without the list it is ended so.
        let before = signals(other.id());
        let signal = other.wait().unwrap().signal();
        assert_eq!((refused, ended), ([true; 3], None));
        assert_eq!((before, signal), ([false; 3], Some(libc::SIGTERM)));
    }

    #[test]
    fn a_socket_of_its_own_writes_to_none_that_has_a_name() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        std::fs::create_dir_all(&folder).unwrap();
        // A socket's whole name may have 107 bytes.
        std::env::set_current_dir(folder).unwrap();
        let name = format!("{}-named", std::process::id());
        let named = UnixDatagram::bind(&name).unwrap();
        named.set_nonblocking(true).unwrap();
        let (by, _other) = UnixDatagram::pair().unwrap();
        let refused = held(|| {
            let sent = by.send_to(b"held", &name).map_err(|it| it.kind());
            let pair = UnixDatagram::pair().map(drop).map_err(|it| it.kind());
            (sent, pair)
        });
        let mut heard = [0; 8];
        let came = named.recv(&mut heard).map_err(|it| it.kind());
        // Without the list it arrives.
        by.send_to(b"free", &name).unwrap();
        assert_eq!(named.recv(&mut heard).unwrap(), 4);
        std::fs::remove_file(&name).unwrap();
        let no = ErrorKind::PermissionDenied;
        let refusals = (Err(no), Err(no));
        assert_eq!((refused, came), (refusals, Err(ErrorKind::WouldBlock)));
    }

    #[test]
    fn a_call_on_the_list_does_no_more_than_decoding_takes() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let (own, socket) = (i64::from(std::process::id()), ours.as_raw_fd().into());
        let page = 4_096;
        let shared = (libc::MAP_SHARED | libc::MAP_ANONYMOUS).into();
        let private = (libc::MAP_PRIVATE | libc::MAP_ANONYMOUS).into();
        let given = |a: i64, b: i64| [a, b, 0, 0, 0, 0];
        let refused = held(|| {
            [
                // Memory that no limit counts.
                is_refused(libc::SYS_mmap, [0, page, 0, shared, -1, 0]),
                // A lock on a file that others have open too, and a larger pipe.
                is_refused(libc::SYS_fcntl, given(socket, libc::F_SETLK.into())),
                is_refused(libc::SYS_fcntl, given(socket, libc::F_SETPIPE_SZ.into())),
                // Itself opened, to be looked into.
                is_refused(libc::SYS_prctl, given(libc::PR_SET_PTRACER.into(), -1)),
                is_refused(libc::SYS_prctl, given(libc::PR_SET_DUMPABLE.into(), 1)),
                // The limits of another process, a signal to one, and a new one.
                is_refused(libc::SYS_prlimit64, given(1, 0)),
                is_refused(libc::SYS_tgkill, given(1, 1)),
                is_refused(libc::SYS_clone, given(libc::CLONE_VM.into(), 0)),
            ]
        });
        assert_eq!(refused, [true; 8]);
        let refused = held(|| {
            [
                is_refused(libc::SYS_mmap, [0, page, 0, private, -1, 0]),
                is_refused(libc::SYS_fcntl, given(socket, libc::F_GETFL.into())),
                is_refused(libc::SYS_prlimit64, given(own, 0)),
            ]
        });
        assert_eq!(refused, [false; 3]);
    }
}
