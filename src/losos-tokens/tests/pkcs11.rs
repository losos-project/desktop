//! What the PKCS#11 connection's two ends do with the socket systemd gives
//! them as stdin.

use std::io::Read as _;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Output, Stdio};

/// Runs losos-tokens with one end of a connection as its stdin, and gives
/// its output with the other end.
fn run(args: &[&str]) -> (Output, UnixStream) {
    let (near, far) = UnixStream::pair().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_losos-tokens"))
        .args(args)
        .stdin(Stdio::from(OwnedFd::from(far)))
        .output()
        .unwrap();
    (output, near)
}

#[test]
fn a_client_sees_the_end_when_there_is_no_machine() {
    // No machine has this address, and anyone but root is refused before.
    let (_, mut client) = run(&["pkcs11-relay", "--machine-cid", "4294967000"]);
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
}

#[test]
fn a_connection_that_is_not_from_the_host_runs_nothing() {
    let (output, mut client) = run(&["pkcs11-serve", "--", "echo", "ran"]);
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"");
    assert_eq!(client.read(&mut [0; 1]).unwrap(), 0);
}
