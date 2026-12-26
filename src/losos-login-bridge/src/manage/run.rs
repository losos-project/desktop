//! Carrying out one step, and how it ended.

use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use super::{link::BoxLink, log::Log};
use crate::{homed, join::Joined};

/// The channel picked on this computer, as losos-update-channel keeps it.
const CHANNEL_FILE: &str = "/var/lib/losos/update-channel";

/// How often a running job tells the box it is alive; the box gives up on
/// a computer after two minutes of silence.
const HEARTBEAT: Duration = Duration::from_secs(30);

/// How a step ended.
pub(super) enum Ended {
    Done,
    Failed(String),
    Stopped,
}

/// Runs `cmd`, telling the box it is alive every [`HEARTBEAT`], and stops
/// it when the box says the run was cancelled or the job's time is up.
pub(super) fn run(
    link: &BoxLink,
    id: &str,
    deadline: Instant,
    cmd: &mut Command,
    log: &mut Log,
) -> Ended {
    let mut child = match cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            return Ended::Failed(format!("cannot start {}: {e}", cmd.get_program().display()))
        }
    };
    let mut beat = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => return Ended::Failed(e.to_string()),
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Ended::Failed("the job's time ran out".into());
        }
        if beat.elapsed() >= HEARTBEAT {
            beat = Instant::now();
            if link.report(id, &log.take(), None) {
                let _ = child.kill();
                let _ = child.wait();
                return Ended::Stopped;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    match child.wait_with_output() {
        Ok(out) => {
            log.output(&out.stdout);
            log.output(&out.stderr);
            if out.status.success() {
                Ended::Done
            } else {
                Ended::Failed(format!(
                    "{} ended with {}",
                    cmd.get_program().display(),
                    out.status
                ))
            }
        }
        Err(e) => Ended::Failed(e.to_string()),
    }
}

/// What this computer is: its version, channel and company accounts.
pub(super) fn status(joined: &Joined, log: &mut Log) -> Ended {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    for line in release.lines() {
        if let Some(v) = line
            .strip_prefix("PRETTY_NAME=")
            .or_else(|| line.strip_prefix("IMAGE_VERSION="))
        {
            log.line(v.trim_matches('"'));
        }
    }
    // What losos-update-channel wrote when someone picked one; otherwise
    // the image's own (nixos/modules/update-source.nix).
    let channel = std::fs::read_to_string(CHANNEL_FILE).unwrap_or_default();
    let channel = channel.trim();
    log.line(&format!(
        "Update channel: {}",
        if channel.is_empty() {
            "the image's own"
        } else {
            channel
        }
    ));
    for (name, record) in crate::sync::homes() {
        if record.is_company(joined) {
            log.line(&format!(
                "Company account {name}{}",
                if record.locked { " (locked)" } else { "" }
            ));
        }
    }
    Ended::Done
}

/// A company account by `user`, or why not.
pub(super) fn company_account(joined: &Joined, user: &str) -> Result<(), String> {
    match homed::lookup(user) {
        homed::Known::Home(record) if record.is_company(joined) => Ok(()),
        _ => Err(format!("{user} is not a company account on this computer")),
    }
}
