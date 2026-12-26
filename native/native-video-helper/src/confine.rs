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

/// What decoding calls. All else is answered with "not allowed", so that a library that only tries goes on: among it are
/// `execve`, `connect`, `socket`, `ptrace`, `kill` and `ioctl`. `docs/decisions/0012-media.md` says which of these were seen.
const CALLS: &[libc::c_long] = &[
    // Memory. A decoder's own tables of machine code are made by `mmap` and `mprotect` too, and so is a library's code.
    libc::SYS_brk,
    libc::SYS_madvise,
    libc::SYS_mmap,
    libc::SYS_mprotect,
    libc::SYS_mremap,
    libc::SYS_munmap,
    // The file, the libraries and what the system says of itself, each held by Landlock to where it lies.
    libc::SYS_close,
    libc::SYS_faccessat,
    libc::SYS_faccessat2,
    libc::SYS_fcntl,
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
    libc::SYS_sendto,
    libc::SYS_write,
    libc::SYS_writev,
    // Threads. `clone` is let through for a thread alone, below. The filter can't look into what `clone3` is given, so that is
    // answered as by a kernel without it, and the C library then takes the first.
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
    libc::SYS_socketpair,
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
    libc::SYS_prctl,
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

fn calls() -> Option<()> {
    let own = u64::from(std::process::id());
    // Of these the first argument says which process is meant: this one, by its number or, for the second, by zero.
    let is = |to: u64| {
        let is = SeccompCondition::new(0, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, to);
        SeccompRule::new(vec![is.ok()?]).ok()
    };
    let mut rules: BTreeMap<_, _> = CALLS.iter().map(|&call| (call, vec![])).collect();
    let thread = u64::from(libc::CLONE_THREAD.unsigned_abs());
    let is_thread = SeccompCondition::new(
        0,
        SeccompCmpArgLen::Dword,
        SeccompCmpOp::MaskedEq(thread),
        thread,
    );
    let is_thread = SeccompRule::new(vec![is_thread.ok()?]).ok()?;
    rules.insert(libc::SYS_clone, vec![is_thread]);
    rules.insert(libc::SYS_tgkill, vec![is(own)?]);
    rules.insert(libc::SYS_prlimit64, vec![is(own)?, is(0)?]);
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
    use std::io::ErrorKind;
    use std::net::{TcpListener, TcpStream, UdpSocket};
    use std::os::unix::net::UnixStream;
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
}
