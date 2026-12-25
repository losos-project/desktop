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
                systemctl(&["stop", &unit]);
            }
            if !running || !ours {
                self.prepare(person)?;
                info!(person = %person.name, "starting the portal machine");
                if !systemctl(&["start", &unit]) {
                    return Err(io::Error::other(format!("{unit} did not start")));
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

    /// What the machine needs for `person`: who they are, and their home
    /// and drives shared into it at the same paths as here.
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
        let devices = Path::new("/run/losos-service-machines")
            .join(&self.config.machine)
            .join("devices");
        std::fs::create_dir_all(&devices)?;
        std::fs::write(
            devices.join("portal-person.xml"),
            format!(
                "<filesystem type='mount' accessmode='squash'>\n  <source dir='{PERSON_DIR}'/>\n  <target dir='person'/>\n  <readonly/>\n</filesystem>\n"
            ),
        )?;
        for (tag, dir) in [("home", person.home.as_path()), ("media", media.as_path())] {
            std::fs::write(
                devices.join(format!("portal-{tag}.xml")),
                format!(
                    "<filesystem type='mount' accessmode='passthrough'>\n  <driver type='virtiofs'/>\n  <source dir='{}'/>\n  <target dir='{tag}'/>\n</filesystem>\n",
                    xml_escape(&dir.to_string_lossy())
                ),
            )?;
        }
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

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .args(args)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
