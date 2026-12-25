//! The network machine's one program (docs/network-machine.md).
//!
//!     losos-netd init [<config>]     PID 1: starts the daemon, reaps
//!     losos-netd daemon [<config>]   runs the cards and routing, answers nmcli
//!     losos-netd nmcli <arg>...      nmcli's subset that derisk and Danube use
//!     losos-netd apply               looks at the host's flags now, and says
//!                                    whether schizo mode is as the host asks
//!     losos-netd edge status         the edge traffic leaves through, as JSON
//!     losos-netd edge chain          the Tor gateway's file for that edge
//!     losos-netd dhcp <event>        udhcpc's hook

mod client;
mod daemon;
mod edge_run;
mod init;
mod mdns;
mod start;

use std::io::{self, IsTerminal};
use std::process::ExitCode;

use miette::{miette, IntoDiagnostic};
use tracing_subscriber::EnvFilter;

use client::client;
use init::init;
use start::run_daemon;

/// Where network-machine.nix puts the configuration in the initrd.
const CONFIG: &str = "/etc/losos-netd.conf";

/// The request `losos-netd apply` sends on the control socket, which no
/// nmcli command line starts with.
pub const APPLY: &str = "\u{1}apply";
/// And `losos-netd edge`'s.
pub const EDGE: &str = "\u{1}edge";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str);
    // The daemon and init log to the console, which is the machine's
    // serial port and so `virsh console` and libvirt's log on the host. A
    // client's stderr is its caller's, so it logs only what goes wrong.
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| {
            EnvFilter::new(match command {
                Some("init" | "daemon") => "info",
                _ => "warn",
            })
        }))
        .with_writer(io::stderr)
        .with_ansi(io::stderr().is_terminal())
        .without_time()
        .init();

    let config_path = || args.get(1).map(String::as_str).unwrap_or(CONFIG);
    let result = match command {
        Some("init") => init(config_path()),
        Some("daemon") => run_daemon(config_path()),
        Some("nmcli") => return client(&args[1..]),
        Some("apply") => return client(&[APPLY.to_owned()]),
        Some("edge") if args.len() == 2 => return client(&[EDGE.to_owned(), args[1].clone()]),
        Some("dhcp") if args.len() == 2 => daemon::dhcp_hook(&args[1]).into_diagnostic(),
        _ => Err(miette!(
            "usage: losos-netd init|daemon [<config>]\n       \
             losos-netd nmcli <arg>...\n       \
             losos-netd apply\n       \
             losos-netd edge status|chain\n       \
             losos-netd dhcp <event>"
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:?}");
            ExitCode::FAILURE
        }
    }
}

/// Powers the machine off, after writing out what the disks hold. libvirt
/// sees the machine stop, which is what its shutdown waits for.
pub fn power_off() -> ! {
    // SAFETY: sync and reboot take no pointers; reboot only returns on
    // failure, which leaves nothing to do but stop.
    unsafe {
        libc::sync();
        libc::reboot(libc::LINUX_REBOOT_CMD_POWER_OFF);
    }
    std::process::exit(1)
}
