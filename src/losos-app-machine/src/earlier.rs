//! What of an app runs already when it is opened.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use miette::{Result, bail};
use rustix::process::{Pid, Signal, kill_process};

use crate::hold::Kept;
use crate::instance::Instance;
use crate::names::AppId;
use crate::person::Person;

/// The instances of an app before this one, by their launchers.
#[derive(Debug)]
pub struct Earlier<'a> {
    person: &'a Person,
    app: &'a AppId,
    launchers: Vec<u32>,
    /// Whether that is the one the desktop opened ahead of time: there is no
    /// other beside it.
    waits: bool,
}

impl<'a> Earlier<'a> {
    pub fn of(person: &'a Person, app: &'a AppId) -> Self {
        let mut launchers = Instance::running(person, app);
        launchers.retain(|launcher| *launcher != std::process::id());
        Self {
            waits: !launchers.is_empty() && person.waiting(app).exists(),
            launchers,
            app,
            person,
        }
    }

    /// Of one app, only one waits, and none while the app is open: most apps
    /// would have the open one show itself.
    pub fn refuse(&self) -> Result<()> {
        if !self.launchers.is_empty() {
            bail!("the app is open already");
        }
        Ok(())
    }

    /// Ends the one that waits, if one does. The desktop would have shown it
    /// if it could; this start has files or arguments, or comes from a
    /// terminal, and the app would hand them to the one nobody sees.
    pub fn end_waiting(&self) {
        if self.launchers.is_empty() {
            // One that was killed left it, and what asks the person would
            // take this app for one they have not opened.
            let _ = std::fs::remove_file(self.person.waiting(self.app));
        }
        if !self.waits {
            return;
        }
        for &launcher in &self.launchers {
            Self::thaw(launcher);
            let Some(pid) = i32::try_from(launcher).ok().and_then(Pid::from_raw) else {
                continue;
            };
            // What it started ends with it.
            if kill_process(pid, Signal::TERM).is_err() {
                continue;
            }
            let gone = || !Path::new("/proc").join(launcher.to_string()).exists();
            if !(0..500).any(|_| {
                sleep(Duration::from_millis(10));
                gone()
            }) {
                tracing::warn!("the app that waited does not end");
                continue;
            }
            // Its network, stopped, would not notice and stay for ever.
            Kept::left_by(self.person, self.app, launcher);
            Instance::forget(self.person, launcher);
        }
    }

    /// Frozen, it cannot end. The desktop has it in a unit of its own.
    fn thaw(launcher: u32) {
        let own = std::fs::read_to_string(format!("/proc/{launcher}/cgroup"));
        let own = own.unwrap_or_default();
        if let Some(group) = own.lines().find_map(|line| line.strip_prefix("0::/")) {
            let freezer = Path::new("/sys/fs/cgroup").join(group);
            let _ = std::fs::write(freezer.join("cgroup.freeze"), "0");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn one_that_waits_makes_room_and_one_that_is_open_stays() {
        let folder = tempfile::tempdir().unwrap();
        let person = Person {
            uid: 1000,
            gid: 1000,
            home: folder.path().join("home"),
            runtime: folder.path().join("run"),
        };
        let app = AppId::parse("org.gimp.GIMP").unwrap();
        let made = Instance::create(&person, &app).unwrap();
        assert!(Earlier::of(&person, &app).refuse().is_ok());
        // The same folders, for a launcher that is another program.
        let mut launcher = Command::new("sleep").arg("60").spawn().unwrap();
        let id = launcher.id().to_string();
        let other = made.folder().with_file_name(id);
        std::fs::rename(made.folder(), &other).unwrap();

        let earlier = Earlier::of(&person, &app);
        assert!(earlier.refuse().is_err());
        earlier.end_waiting();
        assert!(launcher.try_wait().unwrap().is_none());

        let waiting = person.waiting(&app);
        std::fs::create_dir_all(waiting.parent().unwrap()).unwrap();
        std::fs::write(&waiting, "").unwrap();
        let ended = std::thread::spawn(move || launcher.wait().unwrap());
        Earlier::of(&person, &app).end_waiting();
        assert!(!ended.join().unwrap().success());
        assert!(!other.exists());

        std::fs::write(&waiting, "").unwrap();
        Earlier::of(&person, &app).end_waiting();
        assert!(!waiting.exists());
    }
}
