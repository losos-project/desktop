//! What a machine's unit is asked from outside of it.

use std::{fs, path::Path};

use losos_vm::Monitor;
use serde_json::json;

use crate::{Error, Name, Result, host::Tool, unit::Unit};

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

    /// Asks the machine `name` to shut down, as its power button would, and
    /// does not wait until it has.
    ///
    /// # Errors
    /// It does not run.
    pub fn shut_down(name: &Name) -> Result<()> {
        Unit::monitor(name)?.run("system_powerdown", &json!({}))?;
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
        let channels = monitor.run("query-chardev", &json!({}))?;
        let agent = channels.as_array().is_some_and(|channels| {
            channels
                .iter()
                .any(|channel| channel["label"] == "agent" && channel["frontend-open"] == true)
        });
        Ok((status.to_owned(), agent))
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
    /// gives the socket it is at. Only the folder is opened up: it is root's
    /// to name, and what is in it is the machine's.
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
