//! The connection to a system's file server. sshfs starts one whenever it
//! has none, so a system can stop or sleep under a folder that stays: whoever
//! looks into it next wakes the system.

use std::{
    collections::HashMap,
    fs, io,
    os::unix::process::CommandExt as _,
    path::Path,
    process::{Command, Stdio},
};

use losos_words::t;

use crate::system::System;

/// The connection of one system.
#[derive(Clone, Copy, Debug)]
pub struct Link(System);

impl Link {
    pub const fn to(system: System) -> Self {
        Self(system)
    }

    /// Becomes the program that passes the files on, once the system is on.
    /// Nothing but that may say anything on standard output.
    pub fn serve(self) -> String {
        let command = self.0.command();
        // Not while it falls asleep: this waits until it has.
        let started = Command::new("losos-guest-sleep")
            .args(["using", self.0.key(), &command, "start"])
            .stdin(Stdio::null())
            .stdout(io::stderr())
            .status();
        if !started.is_ok_and(|status| status.success()) {
            return t!("%{name} did not start", name = self.0.name());
        }
        let why = Command::new(&command).arg("files").exec();
        format!("{command}: {why}")
    }

    /// Ends the connection that `unit` has, and leaves its sshfs.
    pub fn cut(unit: &str) -> Result<(), String> {
        let failed = |why: io::Error| format!("{unit}: {why}");
        let shown = Command::new("systemctl")
            .args(["--user", "show", "--property=MainPID,ControlGroup", unit])
            .output()
            .map_err(failed)?;
        let shown = String::from_utf8_lossy(&shown.stdout);
        let about: HashMap<_, _> = shown.lines().filter_map(|l| l.split_once('=')).collect();
        let (Some(main), Some(group)) = (about.get("MainPID"), about.get("ControlGroup")) else {
            return Ok(());
        };
        // A unit that is off has none.
        let Some(group) = group.strip_prefix('/').filter(|group| !group.is_empty()) else {
            return Ok(());
        };
        let group = Path::new("/sys/fs/cgroup").join(group);
        let all = fs::read_to_string(group.join("cgroup.procs")).map_err(failed)?;
        let rest: Vec<&str> = all.lines().filter(|one| one != main).collect();
        if !rest.is_empty() {
            let _ = Command::new("kill").args(rest).status().map_err(failed)?;
        }
        Ok(())
    }
}
