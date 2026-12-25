//! The wire format and the access rules of `losos-vm-call`.
//!
//! A call is one connection. The caller sends its arguments, then its
//! standard input, and the machine sends back the command's standard output
//! and standard error as they come, then how it exited. Each piece is a
//! frame: a tag byte, a big-endian `u32` length, and that many bytes.

mod access;
mod frame;
mod ports;
pub use access::{allowed, parse_calls, user_state_active, Allow, Call};
pub use frame::{
    decode_args, encode_args, read_frame, write_frame, ARGS, EXIT, MAX_FRAME, STDERR, STDIN,
    STDIN_END, STDOUT,
};
pub use ports::{next_ports, PRIVILEGED_PORTS};

/// The vsock address of the host, the only peer a machine takes calls from.
pub const HOST_CID: u32 = 2;

/// Where the host's relay listens for each call, as `<name>.sock`.
pub const SOCKET_DIR: &str = "/run/losos-vm-call";

/// The status a shell would report for `status`.
#[must_use]
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .or_else(|| status.signal().map(|signal| 128 + signal))
        .unwrap_or(1)
}
