//! What a program in the sandbox gets of the descriptors its launcher was
//! started with, checked with the kernel's own namespaces.

use std::io::{pipe, Read as _, Write as _};
use std::os::fd::{AsRawFd as _, RawFd};
use std::process::{Command, Stdio};

use nix::unistd::{close, dup2};

/// Whether this machine lets a program build a sandbox at all; a container
/// or a build sandbox may not.
fn namespaces_work() -> bool {
    let options = ["--user", "--map-root-user", "--mount", "--pid", "--fork"];
    Command::new("unshare")
        .args(options)
        .args(["--mount-proc", "true"])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Leaves `contents` to be read from descriptor `number` by a child.
fn offer(number: RawFd, contents: &[u8]) {
    let (reader, mut writer) = pipe().unwrap();
    writer.write_all(contents).unwrap();
    // dup2 clears close-on-exec, so a child inherits the copy.
    dup2(reader.as_raw_fd(), number).unwrap();
}

/// One seccomp instruction, `BPF_RET | BPF_K` with `SECCOMP_RET_ALLOW`.
fn allow_everything() -> Vec<u8> {
    let mut program = 0x06u16.to_ne_bytes().to_vec();
    program.extend([0, 0]);
    program.extend(libc::SECCOMP_RET_ALLOW.to_ne_bytes());
    program
}

#[test]
fn a_program_gets_its_descriptors_at_their_numbers() {
    if !namespaces_work() {
        eprintln!("skipped: no user namespaces here");
        return;
    }
    let (arguments, data, seccomp, info, carried) = (601, 602, 603, 604, 700);
    offer(arguments, b"--unshare-pid\0--proc\0/proc\0--dev\0/dev\0");
    offer(data, b"from WebKit\n");
    offer(seccomp, &allow_everything());
    let (mut told, tell) = pipe().unwrap();
    dup2(tell.as_raw_fd(), info).unwrap();
    let (mut heard, say) = pipe().unwrap();
    dup2(say.as_raw_fd(), carried).unwrap();
    drop((tell, say));

    // The shell's own commands only: /bin/sh may be all there is.
    let script = "read line < /data; echo \"$line\"
        read line; echo \"$line\"
        while read key value; do
            case $key in NoNewPrivs:|Seccomp:) echo \"$key$value\";; esac
        done < /proc/self/status
        for number in 601 602 603 604; do
            [ -e /proc/$$/fd/$number ] && echo \"$number leaked\"
        done
        echo said > /proc/$$/fd/700
        exit 7";
    let mut launcher = Command::new(env!("CARGO_BIN_EXE_danube-sandbox"));
    launcher.args(["--args", "601", "--file", "602", "/data"]);
    launcher.args(["--seccomp", "603", "--info-fd", "604"]);
    for path in ["/usr", "/bin", "/lib", "/lib64", "/nix/store"] {
        launcher.args(["--ro-bind-try", path, path]);
    }
    let mut child = launcher
        .args(["--", "/bin/sh", "-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    for number in [arguments, data, seccomp, info, carried] {
        close(number).unwrap();
    }
    child.stdin.take().unwrap().write_all(b"stdin\n").unwrap();
    let output = child.wait_with_output().unwrap();

    let printed = String::from_utf8(output.stdout).unwrap();
    assert_eq!(printed, "from WebKit\nstdin\nNoNewPrivs:1\nSeccomp:2\n");
    assert_eq!(output.status.code(), Some(7));
    // Both pipes end, so no copy of either was left open.
    let mut text = String::new();
    heard.read_to_string(&mut text).unwrap();
    assert_eq!(text, "said\n");
    text.clear();
    told.read_to_string(&mut text).unwrap();
    assert!(text.starts_with("{\"child-pid\": "), "{text}");
}
