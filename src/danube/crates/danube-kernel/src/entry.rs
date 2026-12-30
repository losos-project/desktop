//! Handing a container its first steps.

use std::ffi::CString;

use hakoniwa::{Command, Container};
use libc::sock_filter;

use crate::enter::Enter;

// `Entry::command`'s closure allocates after a fork, which musl does not
// promise to survive in a program with threads.
#[cfg(not(target_env = "gnu"))]
compile_error!("danube-kernel counts on glibc's malloc working after a fork");

/// What a container runs first: it takes back the descriptors the launcher
/// sends over its stdin, loads the seccomp program and becomes `program`.
///
/// It exits with 126 when one of those steps fails, and with 127 when the
/// program cannot be started.
pub struct Entry {
    descriptors: usize,
    seccomp: Option<Vec<sock_filter>>,
    program: Vec<CString>,
}

/// How much one message to the container holds.
#[derive(Clone, Copy)]
#[repr(usize)]
pub(crate) enum Message {
    /// At most this many descriptors, the real stdin not counted (the
    /// kernel's `SCM_MAX_FD` is 253).
    Descriptors = 250,
}

impl Entry {
    /// For a launcher that sends `descriptors` descriptors, its real stdin
    /// not counted; `None` when one message cannot hold them. `seccomp` is
    /// loaded just before `program` starts, which is the program's path and
    /// its arguments from its own name on.
    #[must_use]
    pub fn new(
        descriptors: usize,
        seccomp: Option<Vec<sock_filter>>,
        program: Vec<CString>,
    ) -> Option<Self> {
        (descriptors <= Message::Descriptors as usize).then_some(Self {
            descriptors,
            seccomp,
            program,
        })
    }

    /// The command that runs this in `container`.
    ///
    /// Safe with other threads running, as the browser's launcher has: the
    /// forked child runs `Enter::run` and nothing a caller could pass in.
    #[must_use]
    pub fn command(self, container: &Container) -> Command {
        let run = move || Enter::run(self.descriptors, self.seccomp.as_deref(), &self.program);
        // SAFETY: the child has only the thread that forked, so what it runs
        // may wait for no lock another one held. `Enter::run` makes system calls
        // on data `run` owns and takes no lock but malloc's, which glibc
        // frees in a forked child; Hakoniwa allocates there before it too.
        unsafe { container.command_from_closure(run) }
    }
}
