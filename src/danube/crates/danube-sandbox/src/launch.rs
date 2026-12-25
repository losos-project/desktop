//! Turning a [`Plan`] into a running Hakoniwa container.
//!
//! Hakoniwa closes every descriptor but the standard three before the
//! program starts, and a sandboxed web process needs its IPC socket, which
//! WebKit names by number on its command line. So the container's stdin is
//! one end of a socket pair: once the container is up, the launcher sends
//! every descriptor it was given over it (`SCM_RIGHTS`), and the first thing
//! that runs inside puts each back at its own number, restores the real
//! stdin, loads WebKit's seccomp program if there is one, and execs.

mod container;
mod enter;
mod mounts;

use std::collections::BTreeSet;
use std::ffi::CString;
use std::io::IoSlice;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::process::ExitCode;

use hakoniwa::Stdio;
use libc::sock_filter;
use nix::sys::socket::{
    sendmsg, socketpair, AddressFamily, ControlMessage, MsgFlags, SockFlag, SockType,
};
use tracing::debug;

use crate::{Error, Plan};
use container::container;
use enter::enter;

/// At most this many descriptors go in one message (the kernel's
/// `SCM_MAX_FD` is 253).
const MAX_FDS: usize = 250;

/// Every descriptor this process has open from 3 up, but `skip`.
fn open_fds(skip: &[RawFd]) -> Vec<RawFd> {
    let Ok(dir) = std::fs::read_dir("/proc/self/fd") else {
        return Vec::new();
    };
    let mut fds: BTreeSet<RawFd> = dir
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .filter(|fd| *fd > 2 && !skip.contains(fd))
        .collect();
    // The directory listing's own descriptor is closed by now; drop any
    // number that no longer refers to anything.
    // SAFETY: F_GETFD only inspects the descriptor table.
    fds.retain(|fd| unsafe { libc::fcntl(*fd, libc::F_GETFD) } != -1);
    fds.into_iter().collect()
}

/// The instructions of a compiled seccomp program, which WebKit hands over
/// as the bytes of `struct sock_filter`s.
fn instructions(program: &[u8]) -> Vec<sock_filter> {
    program
        .as_chunks::<{ size_of::<sock_filter>() }>()
        .0
        .iter()
        .map(|bytes| sock_filter {
            code: u16::from_ne_bytes([bytes[0], bytes[1]]),
            jt: bytes[2],
            jf: bytes[3],
            k: u32::from_ne_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
        })
        .collect()
}

/// Runs `plan`'s program in its sandbox and waits for it, exiting as it
/// does.
///
/// # Errors
/// When the sandbox cannot be started, or the open descriptors cannot be
/// passed into it.
pub fn run(plan: Plan) -> Result<ExitCode, Error> {
    // The launcher dies with whoever started it (WebKit, or the desktop
    // for the whole browser), and Hakoniwa makes the container die with
    // the launcher, so nothing outlives its parent.
    // SAFETY: prctl on this process.
    unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) };

    let carried = if plan.no_inherited_fds {
        Vec::new()
    } else {
        open_fds(&plan.consumed_fds)
    };
    if carried.len() > MAX_FDS {
        return Err(Error::Pass(std::io::Error::other(
            "too many open descriptors",
        )));
    }
    let (ours, theirs) = socketpair(
        AddressFamily::Unix,
        SockType::Stream,
        None,
        SockFlag::SOCK_CLOEXEC,
    )
    .map_err(|e| Error::Pass(e.into()))?;

    let program: Vec<CString> = plan
        .program
        .iter()
        .map(|a| CString::new(a.as_str()).unwrap_or_default())
        .collect();
    let seccomp = plan.seccomp_bpf.as_deref().map(instructions);
    let count = carried.len();

    let c = container(&plan);
    // SAFETY: the closure runs in the forked child, and only makes the
    // async-signal-safe calls `enter` lists before exec.
    let mut command =
        unsafe { c.command_from_closure(move || enter(count, seccomp.as_deref(), &program)) };
    let mut env: std::collections::HashMap<String, String> = std::env::vars().collect();
    for (key, value) in plan.env {
        match value {
            Some(value) => env.insert(key, value),
            None => env.remove(&key),
        };
    }
    // Not WebKit's business inside: the launcher's own switch.
    env.remove("WEBKIT_SANDBOX_LAUNCHER_INNER");
    command.envs(env);
    command.current_dir(plan.chdir.as_deref().unwrap_or("/"));
    command.stdin(Stdio::from(theirs));
    command.stdout(Stdio::inherit());
    command.stderr(Stdio::inherit());

    let mut child = command.spawn().map_err(Error::Spawn)?;
    debug!(pid = child.id(), program = ?plan.program, "sandbox started");

    // The descriptors, then our stdin as number 0.
    let mut numbers: Vec<u8> = Vec::with_capacity(4 * (count + 1));
    let mut fds: Vec<RawFd> = Vec::with_capacity(count + 1);
    for fd in &carried {
        numbers.extend_from_slice(&fd.to_le_bytes());
        fds.push(*fd);
    }
    numbers.extend_from_slice(&libc::STDIN_FILENO.to_le_bytes());
    fds.push(libc::STDIN_FILENO);
    let iov = [IoSlice::new(&numbers)];
    let rights = [ControlMessage::ScmRights(&fds)];
    sendmsg::<()>(ours.as_raw_fd(), &iov, &rights, MsgFlags::empty(), None)
        .map_err(|e| Error::Pass(e.into()))?;
    drop(ours);
    // The sandbox has its copies; ours would keep WebKit's IPC socket open
    // after the web process died.
    for fd in &carried {
        // SAFETY: closing descriptors this process owns and no longer uses.
        unsafe { libc::close(*fd) };
    }

    if let Some(fd) = plan.info_fd {
        // xdg-desktop-portal reads this to map the sandbox's PIDs.
        // SAFETY: WebKit gave us this descriptor to write.
        let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
        let _ = std::io::Write::write_all(
            &mut file,
            format!("{{\"child-pid\": {}}}\n", child.id()).as_bytes(),
        );
    }

    let status = child.wait().map_err(Error::Spawn)?;
    if !status.success() {
        debug!(code = status.code, reason = %status.reason, "sandboxed program ended");
    }
    Ok(ExitCode::from(
        u8::try_from(status.code.max(0)).unwrap_or(u8::MAX),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seccomp_program_is_read_as_the_kernel_reads_it() {
        // BPF_RET | BPF_K, SECCOMP_RET_ALLOW, with a byte too many.
        let mut bytes = Vec::new();
        bytes.extend(0x06u16.to_ne_bytes());
        bytes.extend([1, 2]);
        bytes.extend(libc::SECCOMP_RET_ALLOW.to_ne_bytes());
        bytes.push(9);
        let read = instructions(&bytes);
        assert_eq!(read.len(), 1);
        let only = &read[0];
        assert_eq!(
            (only.code, only.jt, only.jf, only.k),
            (6, 1, 2, libc::SECCOMP_RET_ALLOW)
        );
    }
}
