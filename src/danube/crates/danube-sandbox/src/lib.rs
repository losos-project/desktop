//! Hakoniwa containers for Danube (docs/danube.md, "Sandbox and
//! hardening").
//!
//! Two sandboxes are built here. [`browser`] is the one the whole browser
//! runs in: its own user, mount, PID, IPC and UTS namespaces, a filesystem
//! of the store, its profile and Downloads, and a seccomp filter. Inside
//! it, WebKit puts each web process in a second, narrower sandbox; WebKit
//! only knows how to ask bwrap for that, so the `danube-sandbox` program
//! takes the arguments WebKit gives bwrap ([`Plan::from_bwrap_args`]) and
//! builds the same sandbox with Hakoniwa, and Landlock over it.
//! WebKit runs it in bwrap's place when the build honours
//! `WEBKIT_SANDBOX_LAUNCHER`. Arch's wpewebkit does not.
//!
//! Both end in [`Plan::run`], which also carries the open file descriptors
//! a sandboxed program needs (WebKit's IPC socket among them) through
//! Hakoniwa, which closes every descriptor but the standard three.

pub mod browser;
mod bwrap;
mod inherited;
mod launch;

use std::os::fd::RawFd;

pub use launch::run;

/// Why a sandbox could not be built or entered.
#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum Error {
    #[error("{0} needs {1} argument(s)")]
    #[diagnostic(code(danube_sandbox::usage))]
    MissingArgument(String, usize),
    #[error("unknown sandbox option {0}")]
    #[diagnostic(
        code(danube_sandbox::unknown),
        help("WebKit passed a bwrap option this launcher does not implement; it needs adding to Plan::from_bwrap_args")
    )]
    Unknown(String),
    #[error("{0} is not a file descriptor")]
    #[diagnostic(code(danube_sandbox::fd))]
    BadFd(String),
    #[error("no program to run in the sandbox")]
    #[diagnostic(code(danube_sandbox::program))]
    NoProgram,
    #[error("cannot read {0}")]
    #[diagnostic(code(danube_sandbox::read))]
    Read(String, #[source] std::io::Error),
    #[error("cannot start the sandbox")]
    #[diagnostic(
        code(danube_sandbox::spawn),
        help("the kernel must allow unprivileged user namespaces (the OS sets kernel.unprivileged_userns_clone)")
    )]
    Spawn(#[source] hakoniwa::Error),
    #[error("cannot pass file descriptors into the sandbox")]
    #[diagnostic(code(danube_sandbox::pass))]
    Pass(#[source] std::io::Error),
}

/// One step of building the sandbox's filesystem, in bwrap's terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// Bind `src` at `dest`; `ro` read-only, `dev` keeping device nodes
    /// usable, `optional` skipping a `src` that does not exist.
    Bind {
        src: String,
        dest: String,
        ro: bool,
        dev: bool,
        optional: bool,
    },
    /// A symbolic link at `link` pointing to `target`.
    Symlink { target: String, link: String },
    /// An empty tmpfs.
    Tmpfs(String),
    /// A procfs for the new PID namespace.
    Proc(String),
    /// A minimal /dev: null, zero, full, random, urandom, tty, pts, shm.
    Dev(String),
    /// An empty directory.
    Dir(String),
    /// A file with these contents.
    File { dest: String, contents: String },
}

/// Namespaces beyond the user and mount ones every sandbox gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unshare {
    Pid,
    Ipc,
    Net,
    Uts,
    Cgroup,
}

/// What Landlock lets the sandboxed program do with a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Read and execute.
    Read,
    /// Read, execute, write, create and remove.
    Write,
    /// As `Read`, and use device nodes.
    Device,
}

/// A sandbox, and what to run in it.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub unshare: Vec<Unshare>,
    pub ops: Vec<Op>,
    /// Environment changes on top of the launcher's own: `Some` sets, `None`
    /// removes.
    pub env: Vec<(String, Option<String>)>,
    /// A compiled seccomp program (`struct sock_filter` array), loaded just
    /// before the program starts: WebKit's own filter for web processes.
    pub seccomp_bpf: Option<Vec<u8>>,
    /// Hakoniwa's own seccomp filter, from [`browser::syscall_denylist`].
    pub deny_syscalls: Vec<&'static str>,
    /// Landlock rules; empty means no Landlock ruleset.
    pub landlock: Vec<(String, Access)>,
    /// Where to write `{"child-pid": N}`, as bwrap's `--info-fd` does.
    pub info_fd: Option<RawFd>,
    /// Descriptors read here and not to be passed on.
    pub consumed_fds: Vec<RawFd>,
    /// Pass the program none of the launcher's descriptors but the standard
    /// three, and leave them open here. WebKit hands its web processes
    /// their IPC sockets as open descriptors, so its launches pass every
    /// one; Danube's own sandboxes (the browser, its bus proxy) are started
    /// from a process that holds a connection to the whole session bus,
    /// which must not reach inside.
    pub no_inherited_fds: bool,
    pub chdir: Option<String>,
    pub program: Vec<String>,
}
