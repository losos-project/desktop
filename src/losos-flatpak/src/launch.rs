//! How the command is started in the machine.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::Job;

/// A way to start a job's command and to stop it.
pub trait Launch: Sync {
    /// The command, its input and output not yet set.
    fn command(&self, job: &Job) -> Command;

    /// Stops it, if it has started. Asked again until it has ended.
    fn stop(&self, job: &Job);
}

/// As the machine's user, in a unit of their systemd manager, where the
/// Store's commands and the apps run: root has no Flatpak of its own.
pub struct UserUnit;

impl UserUnit {
    /// The machine's programs, wherever its store has them.
    const PROGRAMS: &'static str = "/run/current-system/sw/bin";
    /// Runs `flatpak` with the arguments it is given. The profile has the
    /// `PATH` and `XDG_DATA_DIRS`. The terminal is the shell's, and job
    /// control (`set -m`) lends it to `flatpak`, so Ctrl-C ends only that and
    /// the shell passes its status on. systemd would call it a success.
    const SCRIPT: &'static str = r#". /etc/profile; set -m; flatpak "$@"; exit $?"#;
    /// The user's manager (nixos/guest/common.nix), as systemd names it.
    const MANAGER: &'static str = "--machine=user@.host";
    /// Its bus, which is there once it has started. The user is number 1000.
    const BUS: &'static str = "/run/user/1000/bus";

    fn program(name: &str) -> Command {
        let mut command = Command::new(format!("{}/{name}", Self::PROGRAMS));
        command.env("PATH", Self::PROGRAMS);
        command
    }

    /// Waits for what a machine that has just started may not have yet: the
    /// user's manager, and the network, or word that there is none.
    pub fn settle() {
        let deadline = Instant::now() + Duration::from_mins(1);
        while !Path::new(Self::BUS).exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = Self::program("nm-online")
            .args(["-q", "-s", "-t", "30"])
            .stdin(Stdio::null())
            .status();
    }

    /// The shell that [`Self::SCRIPT`] runs in, if it does.
    fn shell(job: &Job) -> Option<u32> {
        let shown = Self::program("systemctl")
            .args(["--user", Self::MANAGER, "show", "--value"])
            .arg("--property=MainPID")
            .arg(job.token.unit())
            .output()
            .ok()?;
        let pid = String::from_utf8(shown.stdout).ok()?.trim().parse().ok()?;
        (pid != 0).then_some(pid)
    }
}

impl Launch for UserUnit {
    fn command(&self, job: &Job) -> Command {
        let mut command = Self::program("systemd-run");
        command
            .args(["--quiet", "--user", Self::MANAGER, "--pipe", "--wait"])
            .args(["--collect", "--expand-environment=no"])
            .arg(format!("--unit={}", job.token.unit()))
            .arg("--description=flatpak, from the host's terminal")
            // Where `flatpak run` finds the way to the host's desktop.
            .args(["--setenv=WAYLAND_DISPLAY=wayland-0", "--setenv=DISPLAY=:0"])
            .arg("--setenv=XDG_SESSION_TYPE=wayland");
        if let Some(kind) = &job.terminal {
            command.arg(format!("--setenv=TERM={kind}"));
        }
        command
            .arg("--")
            .arg(format!("{}/bash", Self::PROGRAMS))
            .args(["-c", Self::SCRIPT, "flatpak"])
            .args(&job.args);
        command
    }

    fn stop(&self, job: &Job) {
        // `flatpak run` moves the app to a unit of its own, so stopping this
        // one would leave it running. Its session is still the shell's.
        if let Some(shell) = Self::shell(job) {
            let _ = Self::program("pkill")
                .args(["-TERM", "--session", &shell.to_string()])
                .status();
        }
        let _ = Self::program("systemctl")
            .args(["--quiet", "--user", Self::MANAGER, "stop"])
            .arg(job.token.unit())
            .stderr(Stdio::null())
            .status();
    }
}
