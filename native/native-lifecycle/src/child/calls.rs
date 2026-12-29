//! [`Calls`]: the system calls that a child of ours may still make once it is held to them, on Linux.

use std::collections::BTreeMap;

use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, apply_filter_all_threads,
};

/// What every child of ours may do, with whatever it gives: compute, on threads of its own, read what is open to it, and
/// write there. [`Calls::least`] has the calls that are let through for some of it alone. None of these opens a file, makes a
/// socket, starts a program or reaches another process.
const LEAST: &[libc::c_long] = &[
    // Memory.
    libc::SYS_brk,
    libc::SYS_madvise,
    libc::SYS_mremap,
    libc::SYS_munmap,
    // What is open already.
    libc::SYS_read,
    libc::SYS_write,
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
    // The time, where the machine has no way to read it without a call.
    libc::SYS_clock_gettime,
    libc::SYS_restart_syscall,
    // Signals of its own: Rust sees by one that a stack is full.
    libc::SYS_rt_sigaction,
    libc::SYS_rt_sigprocmask,
    libc::SYS_rt_sigreturn,
    libc::SYS_sigaltstack,
    // Its own number, by which it ends itself, and chance for a table's keys.
    libc::SYS_getpid,
    libc::SYS_getrandom,
];

/// What an argument of a call has to be, counted from 0. The filter sees numbers, and never what an address points to.
#[derive(Debug, Clone, Copy)]
pub enum Where {
    /// Its lower 32 bits, which are all that the kernel reads of an `int`, are this.
    Is(u8, u32),
    /// Of those bits, the ones of the first number are as in the second.
    Has(u8, u32, u32),
    /// It is no address: all 64 bits are zero.
    IsNone(u8),
}

impl Where {
    fn condition(self) -> Option<SeccompCondition> {
        let (index, long, by, to) = match self {
            Self::Is(index, to) => (index, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, to),
            Self::Has(index, mask, to) => {
                let by = SeccompCmpOp::MaskedEq(mask.into());
                (index, SeccompCmpArgLen::Dword, by, to)
            }
            Self::IsNone(index) => (index, SeccompCmpArgLen::Qword, SeccompCmpOp::Eq, 0),
        };
        SeccompCondition::new(index, long, by, to.into()).ok()
    }
}

/// The calls that are let through. All else is answered with "not allowed", so that a library that only tries goes on.
#[derive(Debug, Clone)]
pub struct Calls(BTreeMap<libc::c_long, Vec<Vec<Where>>>);

impl Calls {
    /// What every child of ours takes, and nothing beside. Its memory is its own and never runs as a program: the setting by
    /// which all that can be read would run (`READ_IMPLIES_EXEC`) doesn't outlive the start of a program of 64 bits.
    pub fn least() -> Self {
        let bits = libc::c_int::cast_unsigned;
        let never_runs = Where::Has(2, bits(libc::PROT_EXEC), 0);
        // Of no file, and not shared: what is shared isn't counted by the limit of memory.
        let own = bits(libc::MAP_PRIVATE | libc::MAP_ANONYMOUS);
        let is_own = Where::Has(3, bits(libc::MAP_TYPE | libc::MAP_ANONYMOUS), own);
        let is_thread = bits(libc::CLONE_THREAD);
        Self(BTreeMap::new())
            .with(LEAST)
            .with_where(libc::SYS_mmap, &[never_runs, is_own])
            .with_where(libc::SYS_mprotect, &[never_runs])
            // A thread, and never a process.
            .with_where(libc::SYS_clone, &[Where::Has(0, is_thread, is_thread)])
            // The name of a thread.
            .with_where(libc::SYS_prctl, &[Where::Is(0, bits(libc::PR_SET_NAME))])
            // A signal to itself, by which it ends.
            .with_where(libc::SYS_tgkill, &[Where::Is(0, std::process::id())])
    }

    /// These too, with whatever they are given.
    #[must_use]
    pub fn with(self, calls: &[libc::c_long]) -> Self {
        calls
            .iter()
            .fold(self, |it, &call| it.with_where(call, &[]))
    }

    /// This one too, where all of these hold. Each way that is added for a call is enough.
    #[must_use]
    pub fn with_where(mut self, call: libc::c_long, all: &[Where]) -> Self {
        self.0.entry(call).or_default().push(all.to_vec());
        self
    }

    /// Holds this process to them, each thread that it has and all that it starts, for as long as it lives. `false` where the
    /// kernel doesn't, as where one of its threads is held to others already.
    #[must_use = "where it is false, nothing holds"]
    pub fn hold(self) -> bool {
        self.held().is_some()
    }

    fn held(self) -> Option<()> {
        let rules = self.0.into_iter().map(|(call, ways)| {
            // By the crate's word for a call that is let through whatever it is given.
            if ways.iter().any(Vec::is_empty) {
                return Some((call, vec![]));
            }
            let rule = |all: Vec<Where>| {
                let all = all.into_iter().map(Where::condition);
                SeccompRule::new(all.collect::<Option<_>>()?).ok()
            };
            let ways = ways.into_iter().map(rule).collect::<Option<_>>()?;
            Some((call, ways))
        });
        let rules = rules.collect::<Option<_>>()?;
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
}

fn filter(
    rules: BTreeMap<libc::c_long, Vec<SeccompRule>>,
    others: SeccompAction,
    these: SeccompAction,
) -> Option<()> {
    let arch = std::env::consts::ARCH.try_into().ok()?;
    let filter = SeccompFilter::new(rules, others, these, arch).ok()?;
    let program: BpfProgram = filter.try_into().ok()?;
    apply_filter_all_threads(&program).ok()
}
