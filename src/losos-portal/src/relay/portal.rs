//! The portal machine: started for the person who needs it, and stopped
//! once nothing does.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use tracing::{debug, info};

use super::Relay;
use crate::{connect_privileged, Person, PORTAL_CID, SERVE_PORT};

/// What the portal machine is told about the person it runs for.
const PERSON_DIR: &str = "/run/losos-portal/person";

/// Counts a request as running for as long as it lives.
pub(super) struct Busy<'a>(&'a Relay);

impl<'a> Busy<'a> {
    pub(super) fn new(relay: &'a Relay) -> Busy<'a> {
        relay.busy.fetch_add(1, Ordering::SeqCst);
        Busy(relay)
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        *self.0.last.lock().unwrap() = Instant::now();
        self.0.busy.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Relay {
    /// A connection to the portal machine, started for `person` first if it
    /// is not running for them.
    pub(super) fn portal(&self, person: &Person) -> io::Result<vsock::VsockStream> {
        {
            let _one = self.starting.lock().unwrap();
            let unit = self.unit();
            let running = systemctl(&["is-active", "--quiet", &unit]);
            let ours = std::fs::read_to_string(Path::new(PERSON_DIR).join("person"))
                .is_ok_and(|line| line == person_line(person));
            if running && !ours {
                info!(person = %person.name, "the portal machine is someone else's; starting it again");
                // And the sockets of theirs, for the next person's to take
                // their place.
                systemctl(&["stop", &unit, "losos-portal-*@*.socket"]);
            }
            if !running || !ours {
                self.prepare(person)?;
                info!(person = %person.name, "starting the portal machine");
                for unit in Self::shares(person)?.iter().chain([&unit]) {
                    if !systemctl(&["start", unit]) {
                        return Err(io::Error::other(format!("{unit} did not start")));
                    }
                }
            }
        }
        // It may still be booting: try until it answers.
        let deadline = Instant::now() + self.config.boot;
        loop {
            match connect_privileged(PORTAL_CID, SERVE_PORT) {
                Ok(stream) => return Ok(stream),
                Err(e) if Instant::now() < deadline => {
                    debug!(error = %e, "waiting for the portal machine");
                    thread::sleep(Duration::from_millis(250));
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn unit(&self) -> String {
        format!("losos-service-machine-{}.service", self.config.machine)
    }

    /// The sockets that serve the machine the home and the drives of
    /// `person`, and stop with it (modules/portal-machine.nix).
    pub(super) fn shares(person: &Person) -> io::Result<[String; 2]> {
        let name = &person.name;
        // They go by the person's name, as LosOS makes every home.
        if person.home != Path::new("/home").join(name) {
            return Err(io::Error::other(format!(
                "the home of {name} is not /home/{name}"
            )));
        }
        Ok(["home", "media"].map(|tag| format!("losos-portal-{tag}@{name}.socket")))
    }

    /// What the machine needs for `person`: who they are, and the folder
    /// their drives are mounted in.
    fn prepare(&self, person: &Person) -> io::Result<()> {
        std::fs::create_dir_all(PERSON_DIR)?;
        std::fs::write(Path::new(PERSON_DIR).join("person"), person_line(person))?;
        let media = Path::new("/run/media").join(&person.name);
        // Root's, for the person to go through and not to change, as root
        // mounts drives in it by their path. Set each time: udisks may have
        // made it, readable by an ACL that the portal machine does not see.
        std::fs::create_dir_all(&media)?;
        std::os::unix::fs::chown(&media, Some(0), Some(person.gid))?;
        std::fs::set_permissions(&media, std::fs::Permissions::from_mode(0o750))?;
        Ok(())
    }

    /// Stops the machine once it has had nothing to do for the idle time.
    pub(super) fn idle(&self) {
        loop {
            thread::sleep(Duration::from_secs(15));
            if self.busy.load(Ordering::SeqCst) > 0
                || self.last.lock().unwrap().elapsed() < self.config.idle
            {
                continue;
            }
            let _one = self.starting.lock().unwrap();
            let unit = self.unit();
            if systemctl(&["is-active", "--quiet", &unit]) && self.busy.load(Ordering::SeqCst) == 0
            {
                info!("the portal machine is idle; stopping it");
                systemctl(&["stop", &unit]);
            }
        }
    }
}

/// The person file's one line: `name:uid:gid:gecos:home`.
pub(super) fn person_line(person: &Person) -> String {
    format!(
        "{}:{}:{}:{}:{}\n",
        person.name,
        person.uid,
        person.gid,
        person.gecos.replace([':', '\n'], " "),
        person.home.display()
    )
}

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .args(args)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
