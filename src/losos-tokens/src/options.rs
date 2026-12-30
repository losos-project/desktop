//! The command line of `host` and `guest`.

use std::net::Ipv4Addr;
use std::path::PathBuf;

use miette::{bail, miette, Result};
use vsock::VMADDR_CID_HOST;

/// Where pcscd listens, on the host and, for programs, in a machine.
const PCSCD_SOCKET: &str = "/run/pcscd/pcscd.comm";

pub(super) struct HostOptions {
    pub(super) pcscd: PathBuf,
    /// A name for connections from this kernel itself, which only
    /// nixos/tests/tokens.nix gives: it runs both ends on one machine.
    pub(super) loopback: Option<String>,
    /// Localhost ports passed on to the machine that serves each.
    pub(super) forward: Vec<u16>,
}

pub(super) fn host_options(args: &[String]) -> Result<HostOptions> {
    let mut options = HostOptions {
        pcscd: PathBuf::from(PCSCD_SOCKET),
        loopback: None,
        forward: Vec::new(),
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| miette!("{flag} needs a value"))?;
        match flag.as_str() {
            "--pcscd" => options.pcscd = PathBuf::from(value),
            "--loopback-machine" => options.loopback = Some(value.clone()),
            "--forward" => options.forward.push(port(value)?),
            _ => {
                bail!("unknown option {flag}");
            }
        }
    }
    Ok(options)
}

pub(super) struct GuestOptions {
    pub(super) pcsc_socket: PathBuf,
    /// The host's vsock address: `VMADDR_CID_HOST`, or this kernel's own
    /// when nixos/tests/tokens.nix runs both ends on one machine.
    pub(super) host_cid: u32,
    /// Localhost ports the host may reach while something here listens.
    pub(super) serve: Vec<u16>,
    /// The address those ports are reached on: 127.0.0.1, or another
    /// loopback address where nixos/tests/tokens.nix runs the host's end,
    /// with its own listener on 127.0.0.1, on the same kernel.
    pub(super) localhost: Ipv4Addr,
    /// Only the readers, for the eID machine, which has no use for a
    /// copy of the person's security keys.
    pub(super) cards_only: bool,
}

pub(super) fn guest_options(args: &[String]) -> Result<GuestOptions> {
    let mut options = GuestOptions {
        pcsc_socket: PathBuf::from(PCSCD_SOCKET),
        host_cid: VMADDR_CID_HOST,
        serve: Vec::new(),
        localhost: Ipv4Addr::LOCALHOST,
        cards_only: false,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        // --cards-only has no value.
        if flag == "--cards-only" {
            options.cards_only = true;
            continue;
        }
        let value = args.next().ok_or_else(|| miette!("{flag} needs a value"))?;
        match flag.as_str() {
            "--pcsc-socket" => options.pcsc_socket = PathBuf::from(value),
            "--host-cid" => {
                options.host_cid = value
                    .parse()
                    .map_err(|_| miette!("--host-cid takes a number"))?;
            }
            "--serve" => options.serve.push(port(value)?),
            "--localhost" => {
                options.localhost = value
                    .parse()
                    .ok()
                    .filter(Ipv4Addr::is_loopback)
                    .ok_or_else(|| miette!("--localhost takes a loopback address"))?;
            }
            _ => {
                bail!("unknown option {flag}");
            }
        }
    }
    Ok(options)
}

pub(super) fn cid(flag: &str, value: &str) -> Result<u32> {
    value.parse().map_err(|_| miette!("{flag} takes a number"))
}

fn port(value: &str) -> Result<u16> {
    value
        .parse()
        .ok()
        .filter(|&p| p != 0)
        .ok_or_else(|| miette!("{value} is not a port"))
}
