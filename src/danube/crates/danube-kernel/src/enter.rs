//! The first thing that runs inside the container.

use std::ffi::CString;
use std::io::IoSliceMut;
use std::os::fd::RawFd;

use libc::sock_filter;
use nix::fcntl::{fcntl, FcntlArg};
use nix::sys::prctl::set_no_new_privs;
use nix::sys::socket::{recvmsg, ControlMessageOwned, MsgFlags};
use nix::unistd::{close, dup2, execv};

use crate::entry::Message;

/// Becoming the program, from inside the container.
pub(crate) struct Enter;

impl Enter {
    /// Inside the container: takes back the descriptors, then becomes the
    /// program. Only returns on failure, with the exit status to use.
    pub(crate) fn run(
        targets_hint: usize,
        seccomp: Option<&[sock_filter]>,
        program: &[CString],
    ) -> i32 {
        // The message: the target numbers as little-endian integers, the last one
        // being the real stdin (0), and the descriptors in the same order.
        let mut numbers = vec![0u8; 4 * (targets_hint + 1)];
        let mut cmsg = nix::cmsg_space!([RawFd; Message::Descriptors as usize + 1]);
        let (count, fds) = {
            let mut iov = [IoSliceMut::new(&mut numbers)];
            let Ok(msg) = recvmsg::<()>(0, &mut iov, Some(&mut cmsg), MsgFlags::MSG_CMSG_CLOEXEC)
            else {
                return 126;
            };
            let mut fds = Vec::new();
            if let Ok(cmsgs) = msg.cmsgs() {
                for c in cmsgs {
                    if let ControlMessageOwned::ScmRights(r) = c {
                        fds.extend(r);
                    }
                }
            }
            (msg.bytes / 4, fds)
        };
        if fds.len() != count {
            return 126;
        }
        let targets: Vec<RawFd> = numbers[..count * 4]
            .chunks(4)
            .map(|b| RawFd::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        // First every received descriptor moves out of the way, above any
        // target, so placing one cannot close another. Just above the highest
        // target, not at a fixed number: the open-file soft limit a systemd unit
        // starts with is 1024, and a number past it fails.
        let above = targets.iter().max().map_or(0, |t| t + 1);
        let mut high = Vec::with_capacity(fds.len());
        for fd in &fds {
            let moved = fcntl(*fd, FcntlArg::F_DUPFD_CLOEXEC(above));
            let _ = close(*fd);
            let Ok(moved) = moved else {
                return 126;
            };
            high.push(moved);
        }
        // The socket the descriptors came on is done with; its number may be
        // a target too (0 is: the real stdin).
        for (target, fd) in targets.iter().zip(&high) {
            // dup2 clears close-on-exec on the copy, so it survives exec.
            if dup2(*fd, *target).is_err() {
                return 126;
            }
            let _ = close(*fd);
        }

        if let Some(bpf) = seccomp {
            // A `struct sock_fprog` over WebKit's program, as bwrap loads it.
            // One too long for it is refused rather than loaded in part.
            let Ok(len) = u16::try_from(bpf.len()) else {
                return 126;
            };
            let prog = libc::sock_fprog {
                len,
                filter: bpf.as_ptr().cast_mut(),
            };
            if set_no_new_privs().is_err() {
                return 126;
            }
            let mode = libc::SECCOMP_MODE_FILTER;
            // SAFETY: `prog` points at `len` instructions in `bpf`, and the kernel
            // copies them before it returns.
            if unsafe { libc::prctl(libc::PR_SET_SECCOMP, mode, &raw const prog) } != 0 {
                return 126;
            }
        }

        // execv keeps the environment Hakoniwa set up for this process.
        if let Some(path) = program.first() {
            let _ = execv(path, program);
        }
        127
    }
}
