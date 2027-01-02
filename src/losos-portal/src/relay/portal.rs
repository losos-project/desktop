//! The portal machine: handed to the person who needs it, and started when
//! it does not run.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use losos_vm::{Folder, Monitor};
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
        self.0.busy.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Relay {
    /// A connection to the portal machine, which runs for `person` from here
    /// on. It may be booting, or making their account: it gets the configured
    /// time to answer.
    pub(super) fn portal(&self, person: &Person) -> io::Result<vsock::VsockStream> {
        {
            let _one = self.starting.lock().unwrap();
            self.run_for(person)?;
        }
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

    /// Has the machine run for `person`: started if it does not run, started
    /// again if it is someone else's, and handed their folders.
    pub(super) fn run_for(&self, person: &Person) -> io::Result<()> {
        match self.whose() {
            Some(line) if line == person_line(person) && Self::served(person)? => return Ok(()),
            Some(_) => {
                info!(person = %person.name, "starting the portal machine again, for them");
                self.end();
            }
            None if !self.runs() => self.end(),
            None => {}
        }
        let unit = self.unit();
        if !systemctl(&["start", &unit]) {
            return Err(io::Error::other(format!("{unit} did not start")));
        }
        self.hand_over(person)
    }

    /// Gives the machine, which has nobody's folders yet, those of `person`.
    /// It makes their account once the last one is in (nixos/guest/portal.nix).
    fn hand_over(&self, person: &Person) -> io::Result<()> {
        Self::prepare(person)?;
        let mut monitor = Monitor::soon(&self.config.machine, Duration::from_secs(20))
            .map_err(io::Error::other)?;
        for (tag, unit) in Self::tags().into_iter().zip(Self::shares(person)?) {
            if !systemctl(&["start", &unit]) {
                return Err(io::Error::other(format!("{unit} did not start")));
            }
            let socket = Self::listens(&unit)?;
            monitor
                .plug_folder(Folder::new(tag, &socket))
                .map_err(io::Error::other)?;
        }
        info!(person = %person.name, "the portal machine has their folders");
        Ok(())
    }

    /// Where the socket `unit` listens, which `systemctl` says as
    /// `/a/path (Stream)`.
    fn listens(unit: &str) -> io::Result<PathBuf> {
        let said = Command::new("systemctl")
            .args(["show", "-P", "Listen", unit])
            .output()?;
        String::from_utf8_lossy(&said.stdout)
            .trim()
            .strip_suffix(" (Stream)")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::other(format!("{unit} listens nowhere")))
    }

    /// The [`person_line`] of whoever's folders the machine has, `None` when
    /// it has nobody's or does not run.
    pub(super) fn whose(&self) -> Option<String> {
        let mut monitor = Monitor::of(&self.config.machine).ok()?;
        Self::tags()
            .iter()
            .any(|tag| monitor.has_folder(tag).unwrap_or_default())
            .then(|| std::fs::read_to_string(Self::person_file()).unwrap_or_default())
    }

    /// Whether the folders of `person` still answer in the machine.
    fn served(person: &Person) -> io::Result<bool> {
        Ok(Self::shares(person)?.iter().all(|socket| {
            let service = socket.replace(".socket", ".service");
            systemctl(&["is-active", "--quiet", &service])
        }))
    }

    /// Stops the machine, and lets go of the folders it had.
    pub(super) fn end(&self) {
        // The sockets too, for the next person's to take their place.
        systemctl(&["stop", &self.unit(), "losos-portal-*@*.socket"]);
        let _ = std::fs::remove_file(Self::person_file());
    }

    pub(super) fn runs(&self) -> bool {
        systemctl(&["is-active", "--quiet", &self.unit()])
    }

    fn unit(&self) -> String {
        format!("losos-service-machine-{}.service", self.config.machine)
    }

    /// The folders the machine is handed, in the order it gets them.
    fn tags() -> [&'static str; 2] {
        ["home", "media"]
    }

    fn person_file() -> PathBuf {
        Path::new(PERSON_DIR).join("person")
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
        Ok(Self::tags().map(|tag| format!("losos-portal-{tag}@{name}.socket")))
    }

    /// What the machine needs for `person`: who they are, and the folder
    /// their drives are mounted in.
    fn prepare(person: &Person) -> io::Result<()> {
        std::fs::create_dir_all(PERSON_DIR)?;
        std::fs::write(Self::person_file(), person_line(person))?;
        let media = Path::new("/run/media").join(&person.name);
        // Root's, for the person to go through and not to change, as root
        // mounts drives in it by their path. Set each time: udisks may have
        // made it, readable by an ACL that the portal machine does not see.
        std::fs::create_dir_all(&media)?;
        std::os::unix::fs::chown(&media, Some(0), Some(person.gid))?;
        std::fs::set_permissions(&media, std::fs::Permissions::from_mode(0o750))?;
        Ok(())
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

pub(super) fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .args(args)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
