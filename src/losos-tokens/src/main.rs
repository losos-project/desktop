//! Security keys and smart card readers stay plugged into the host, and
//! the machines use them through it (docs/tokens.md).
//!
//!     losos-tokens host [--pcscd PATH] [--loopback-machine NAME] [--forward PORT]...
//!         relay the host's keys and pcscd to the machines (the host)
//!     losos-tokens guest [--pcsc-socket PATH] [--host-cid CID] [--serve PORT]... [--localhost ADDR] [--cards-only]
//!         make the host's keys and readers this machine's (a machine)
//!     losos-tokens pkcs11-relay --machine-cid CID
//!         pass a PKCS#11 client on stdin to the eID machine (the host)
//!     losos-tokens pkcs11-serve [--host-cid CID] -- PROGRAM [ARG]...
//!         run PROGRAM on stdin's connection if the host's relay made it
//!         (the eID machine)
//!
//! A FIDO key reaches a machine as a copy: `guest` makes a uhid device for
//! each key the host has, and the host passes CTAPHID reports between that
//! copy and the real key's hidraw device. Every program in the machine, a
//! browser, libfido2 or ssh, sees a key on USB. The host reads just enough
//! CTAPHID to keep each machine on the channels it opened, so no machine
//! sees another's credentials or the host's own sign-in.
//!
//! A smart card reader is the host's pcscd's. `guest` listens where
//! programs look for pcscd, and passes each connection over vsock to `host`,
//! which passes it on to pcscd. One machine holds the readers at a time
//! (`Lease`).
//!
//! A program on a machine's localhost that a page hands work to, such as
//! the eID client a sign-in page redirects to, is reachable from the
//! host's localhost too: `guest --serve PORT` tells the host while
//! something listens on PORT, and `host --forward PORT` listens there and
//! passes each connection to the machine that serves it (`Services`).
//!
//! Signing in to the computer with the eID card takes the Ministry's
//! closed PKCS#11 module, which runs in a machine of its own rather than
//! on the host. `pkcs11-serve` hands each connection from the host's
//! `pkcs11-relay` to `p11-kit remote` there, and the relay is the only
//! way in: it connects from a privileged vsock port, which no program on
//! the host without `CAP_NET_BIND_SERVICE` can, and lets in only root, for
//! homed, and the person at the seat.
//!
//! The host knows which machine a connection is from by the vsock address
//! the kernel stamps on it, never by anything the machine says, and asks
//! libvirt which running machine has that address.

mod guest;
mod host;
mod options;
mod pkcs11;
mod splice;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use miette::miette;
use tracing_subscriber::EnvFilter;

use guest::guest;
use host::host;
use options::{guest_options, host_options};
use pkcs11::{pkcs11_relay, pkcs11_serve};

fn main() -> ExitCode {
    // stderr, which is the journal for a service.
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .without_time()
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("host") => host_options(&args[1..]).and_then(|o| host(&o)),
        Some("guest") => guest_options(&args[1..]).and_then(|o| guest(&o)),
        Some("pkcs11-relay") => pkcs11_relay(&args[1..]),
        Some("pkcs11-serve") => pkcs11_serve(&args[1..]),
        _ => Err(miette!(
            "usage: losos-tokens host [--pcscd PATH] [--loopback-machine NAME] [--forward PORT]... | guest [--pcsc-socket PATH] [--host-cid CID] [--serve PORT]... [--localhost ADDR] [--cards-only] | pkcs11-relay --machine-cid CID | pkcs11-serve [--host-cid CID] -- PROGRAM [ARG]..."
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::FAILURE
        }
    }
}
