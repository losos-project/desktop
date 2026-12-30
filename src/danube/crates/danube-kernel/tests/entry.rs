//! How a container's first steps end, checked with the kernel's own
//! namespaces.

use std::ffi::CString;
use std::io::{pipe, IoSlice};
use std::os::fd::AsRawFd as _;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use danube_kernel::Entry;
use hakoniwa::Container;
use libc::sock_filter;
use nix::sys::socket::{
    sendmsg, socketpair, AddressFamily, ControlMessage, MsgFlags, SockFlag, SockType,
};

/// Whether this machine lets a program build a sandbox at all; a container
/// or a build sandbox may not.
fn namespaces_work() -> bool {
    Command::new("unshare")
        .args(["--user", "--map-root-user", "--mount", "--pid", "--fork"])
        .args(["--mount-proc", "true"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A program of one instruction, `BPF_RET | BPF_K`.
fn always(action: u32) -> sock_filter {
    sock_filter {
        code: 6,
        jt: 0,
        jf: 0,
        k: action,
    }
}

/// Runs `program` as the launcher does, sending it `numbers` as the
/// descriptors' places, and returns its exit status.
fn run(seccomp: Option<Vec<sock_filter>>, numbers: &[i32], program: &[&str]) -> i32 {
    let mut container = Container::new();
    for path in ["/usr", "/bin", "/lib", "/lib64", "/nix/store"] {
        if std::path::Path::new(path).exists() {
            container.bindmount_ro(path, path);
        }
    }
    let program = program.iter().map(|a| CString::new(*a).unwrap()).collect();
    let entry = Entry::new(numbers.len() - 1, seccomp, program).unwrap();
    let stream = SockType::Stream;
    let (ours, theirs) =
        socketpair(AddressFamily::Unix, stream, None, SockFlag::SOCK_CLOEXEC).unwrap();
    let mut command = entry.command(&container);
    command.stdin(hakoniwa::Stdio::from(theirs));
    let mut child = command.spawn().unwrap();
    let (reader, _writer) = pipe().unwrap();
    let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
    let descriptors = vec![reader.as_raw_fd(); numbers.len()];
    let rights = [ControlMessage::ScmRights(&descriptors)];
    let bytes = [IoSlice::new(&bytes)];
    sendmsg::<()>(ours.as_raw_fd(), &bytes, &rights, MsgFlags::empty(), None).unwrap();
    child.wait().unwrap().code
}

#[test]
fn every_failure_has_its_exit_status() {
    if !namespaces_work() {
        eprintln!("skipped: no user namespaces here");
        return;
    }
    let shell = ["/bin/sh", "-c", "exit 7"];
    let allow = always(libc::SECCOMP_RET_ALLOW);
    assert_eq!(run(None, &[0], &shell), 7);
    assert_eq!(run(Some(vec![allow]), &[40, 0], &shell), 7);
    // No program, and none at that path.
    assert_eq!(run(None, &[0], &[]), 127);
    assert_eq!(run(None, &[0], &["/missing"]), 127);
    // Programs the kernel refuses: empty, too long to count, and one that
    // does not end by returning.
    assert_eq!(run(Some(Vec::new()), &[0], &shell), 126);
    assert_eq!(run(Some(vec![allow; 1 << 16]), &[0], &shell), 126);
    let endless = sock_filter { code: 0, ..allow };
    assert_eq!(run(Some(vec![endless]), &[0], &shell), 126);
    // A number no descriptor can have.
    assert_eq!(run(None, &[i32::MAX - 1, 0], &shell), 126);
}

#[test]
fn more_descriptors_than_a_message_holds_are_refused() {
    assert!(Entry::new(250, None, Vec::new()).is_some());
    assert!(Entry::new(251, None, Vec::new()).is_none());
}

#[test]
fn it_starts_while_other_threads_allocate() {
    if !namespaces_work() {
        eprintln!("skipped: no user namespaces here");
        return;
    }
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        for size in [16, 4096, 1 << 20] {
            let stop = &stop;
            scope.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    drop(std::hint::black_box(vec![1u8; size]));
                }
            });
        }
        let codes: Vec<i32> = (0..20)
            .map(|_| run(None, &[0], &["/bin/sh", "-c", "exit 7"]))
            .collect();
        stop.store(true, Ordering::Relaxed);
        assert_eq!(codes, [7; 20]);
    });
}
