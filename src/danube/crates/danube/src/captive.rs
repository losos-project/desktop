//! Captive portals: the sign-in page a hotel or train network shows before
//! it lets anything through.
//!
//! `danube captive-watch` runs in each session (a user service from
//! nixos/modules/danube.nix). Whenever NetworkManager reports a change and
//! says the machine is connected, it fetches [`CHECK_URL`] over plain HTTP, which a portal intercepts. An
//! answer other than [`check::EXPECT`] means a portal is in the way, and it opens
//! `danube --captive-portal`: one window, no tabs, a throwaway profile and
//! no content blockers, which closes by itself once the check passes. The
//! desktop entry's "Sign in to network" action opens the same window by
//! hand.

mod check;

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

pub use check::{check, Verdict, CHECK_URL};

/// Whether `nmcli -t -g STATE general` says the machine is connected:
/// `connected`, or `connected (site only)` or `(local only)`, which is what
/// a portal that answers nothing but its own page can look like.
fn connected(state: &str) -> bool {
    state.trim().starts_with("connected")
}

fn network_state() -> String {
    Command::new("nmcli")
        .args(["-t", "-g", "STATE", "general"])
        .stderr(Stdio::null())
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// Watches for network changes and opens the sign-in window when a portal
/// is in the way. Runs until killed.
///
/// `nmcli monitor` prints a line for every change NetworkManager makes,
/// and a join prints several in a row; they are read on a thread of their
/// own so the burst can be let settle, and checked once. networkd's state
/// file was polled here before, and went with networkd (network.nix).
pub fn watch(danube: &std::path::Path) -> ! {
    loop {
        let (changes, changed) = mpsc::channel();
        let monitor = Command::new("nmcli")
            .arg("monitor")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut monitor = match monitor {
            Ok(child) => child,
            Err(error) => {
                tracing::warn!(%error, "cannot watch NetworkManager");
                std::thread::sleep(Duration::from_secs(30));
                continue;
            }
        };
        if let Some(stdout) = monitor.stdout.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    if line.is_err() || changes.send(()).is_err() {
                        return;
                    }
                }
            });
        }
        // Once at the start, for the network the session began on, then
        // after every change.
        loop {
            // A just-joined network may take a moment to hand out DNS, and
            // the rest of the burst comes meanwhile.
            std::thread::sleep(Duration::from_secs(2));
            while changed.try_recv().is_ok() {}
            if connected(&network_state()) && check() == Verdict::Portal {
                tracing::info!("a captive portal is in the way; opening the sign-in window");
                match Command::new(danube).arg("--captive-portal").status() {
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "cannot open the sign-in window"),
                }
            }
            // nmcli ended: NetworkManager restarted, or went away.
            if changed.recv().is_err() {
                break;
            }
        }
        let _ = monitor.wait();
        std::thread::sleep(Duration::from_secs(3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_networkmanagers_state() {
        assert!(connected("connected\n"));
        assert!(connected("connected (site only)"));
        assert!(!connected("connecting"));
        assert!(!connected("disconnected"));
        assert!(!connected(""));
    }
}
