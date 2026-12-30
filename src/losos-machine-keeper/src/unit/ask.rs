//! What a machine's unit is asked from outside of it.

use std::{fs, path::Path};

use losos_vm::Monitor;
use serde_json::{Value, json};

use crate::{Agent, Error, Name, Result, host::Tool, unit::Unit};

impl Unit {
    /// Whether the machine `name` runs, or is about to.
    #[must_use]
    pub fn is_active(name: &Name) -> bool {
        Tool::run("systemctl", &["show", "-P", "ActiveState", &name.unit()])
            .is_ok_and(|state| state != "inactive" && state != "failed")
    }

    /// Starts the machine `name`, unless it runs.
    ///
    /// # Errors
    /// It did not start; the error is what its unit said last.
    pub fn start(name: &Name) -> Result<()> {
        let unit = name.unit();
        let Err(error) = Tool::run("systemctl", &["start", &unit]) else {
            return Ok(());
        };
        let started = Tool::run("systemctl", &["show", "-P", "InvocationID", &unit])?;
        let of = format!("_SYSTEMD_INVOCATION_ID={started}");
        let said = Tool::run("journalctl", &["-q", "-o", "cat", "-n", "4", &of]);
        match said {
            Ok(said) if !said.is_empty() => Err(Error::Program(said)),
            _ => Err(error),
        }
    }

    /// Asks the machine `name` to shut down and does not wait until it has.
    ///
    /// # Errors
    /// It does not run.
    pub fn shut_down(name: &Name) -> Result<()> {
        Unit::ask_to_end(name, &mut Unit::monitor(name)?)
    }

    /// Through its guest agent where one has started, as a machine that still
    /// starts may miss its power button, and with that otherwise.
    pub(super) fn ask_to_end(name: &Name, monitor: &mut Monitor) -> Result<()> {
        if !Unit::has_agent(monitor)? || Agent::shut_down(name).is_err() {
            monitor.run("system_powerdown", &json!({}))?;
        }
        Ok(())
    }

    /// How the running machine `name` is: `running`, `paused` or `suspended`,
    /// and whether a guest agent has started in it.
    ///
    /// # Errors
    /// It does not run.
    pub fn status(name: &Name) -> Result<(String, bool)> {
        let mut monitor = Unit::monitor(name)?;
        let status = monitor.run("query-status", &json!({}))?;
        let status = status["status"].as_str();
        let rests = |status: &&str| ["paused", "suspended"].contains(status);
        let status = status.filter(rests).unwrap_or("running");
        let status = status.to_owned();
        Ok((status, Unit::has_agent(&mut monitor)?))
    }

    /// Whether a guest agent has started in the machine.
    fn has_agent(monitor: &mut Monitor) -> Result<bool> {
        let channels = monitor.run("query-chardev", &json!({}))?;
        let open =
            |channel: &Value| channel["label"] == "agent" && channel["frontend-open"] == true;
        Ok(channels.as_array().is_some_and(|all| all.iter().any(open)))
    }

    fn monitor(name: &Name) -> Result<Monitor> {
        let folder = Path::new("/run/losos-vm").join(name.instance());
        Ok(Monitor::at(&folder.join("monitor.sock"))?)
    }

    /// Turns the machine `name` off at once, as pulling its plug would. What
    /// it has written is on its disks.
    ///
    /// # Errors
    /// systemd refuses.
    pub fn power_off(name: &Name) -> Result<()> {
        let unit = name.unit();
        Tool::attempt("systemctl", &["kill", "--kill-whom=main", &unit]);
        Tool::run("systemctl", &["stop", &unit]).map(drop)
    }

    /// Lets the account `user` at the machine's screen until it ends, and
    /// gives the socket. Only root's folder that it is in is opened up.
    ///
    /// # Errors
    /// The machine does not run, or has no screen.
    pub fn open_screen(name: &Name, user: u32) -> Result<String> {
        let folder = Path::new("/run/losos-machine-screens").join(name.screen());
        let socket = folder.join("screen.sock");
        if fs::symlink_metadata(&socket).is_err() {
            return Err(Error::Silent("it runs without a screen".to_owned()));
        }
        let folder = folder.display().to_string();
        Tool::run("setfacl", &["-m", &format!("u:{user}:x"), &folder])?;
        Ok(socket.display().to_string())
    }
}
