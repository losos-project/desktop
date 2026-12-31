//! An account to open apps with, empty again for each opening.

use std::{
    fs,
    os::unix::fs::{PermissionsExt as _, chown, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use crate::{
    Failure,
    kit::Kit,
    program::Program,
    way::{Part, Way},
};

#[derive(Debug)]
pub struct Account {
    name: String,
    id: u32,
    home: PathBuf,
    runtime: PathBuf,
}

impl Account {
    /// `apptrial<number>`, which is made when there is none.
    pub fn number(number: usize) -> Result<Self, Failure> {
        let name = format!("apptrial{number}");
        let id = || Program::text(Command::new("id").args(["-u", &name]));
        if id().is_err() {
            Program::output(Command::new("useradd").args(["--create-home", &name]))?;
        }
        let id = id()?;
        Ok(Self {
            home: Path::new("/home").join(&name),
            runtime: Path::new("/run/user").join(&id),
            id: id.parse()?,
            name,
        })
    }

    /// Ends everything it runs and takes away what that left.
    pub fn clear(&self) -> Result<(), Failure> {
        for _ in 0..50 {
            let killed = Command::new("pkill")
                .args(["-KILL", "-U", &self.id.to_string()])
                .status()?;
            // 1 says that there was nothing.
            if killed.code() == Some(1) {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        for mounted in ["doc", ".flatpak"] {
            Command::new("umount")
                .args(["--quiet", "--lazy"])
                .arg(self.runtime.join(mounted))
                .stderr(Stdio::null())
                .status()?;
        }
        for folder in [&self.runtime, &self.home] {
            if folder.exists() {
                fs::remove_dir_all(folder)?;
            }
        }
        Ok(())
    }

    /// A new home and runtime folder, set up for one way.
    fn prepare(&self, way: Way, hardened: &Path, kit: &Kit) -> Result<(), Failure> {
        fs::create_dir_all("/run/user")?;
        let installation = self.home.join(".local/share/flatpak");
        for folder in [
            self.runtime.clone(),
            self.home.clone(),
            self.home.join(".local"),
            self.home.join(".local/share"),
            installation.clone(),
            installation.join("overrides"),
        ] {
            fs::create_dir(&folder)?;
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))?;
            chown(&folder, Some(self.id), Some(self.id))?;
        }
        // Flatpak looks here for a runtime before it does where the apps are.
        if way.has(Part::Allocator) {
            symlink(hardened, installation.join("runtime"))?;
        }
        if way.has(Part::Overrides) && !way.has(Part::SystemCalls) {
            fs::copy(
                kit.path("config/overrides/global"),
                installation.join("overrides/global"),
            )?;
        }
        Ok(())
    }

    /// A program of a new desktop session, with nothing of this one's
    /// environment.
    pub fn session(
        &self,
        way: Way,
        hardened: &Path,
        apps: &Path,
        kit: &Kit,
    ) -> Result<Command, Failure> {
        self.prepare(way, hardened, kit)?;
        let mut command = Command::new(kit.program("setpriv"));
        command
            .args([
                format!("--reuid={}", self.id),
                format!("--regid={}", self.id),
            ])
            .args(["--clear-groups", "--inh-caps=-all", "--"])
            .arg(kit.program("dbus-run-session"))
            .arg("--config-file")
            .arg(kit.path("dbus-1/session.conf"))
            .arg("--")
            .arg(std::env::current_exe()?)
            .current_dir(&self.home)
            .env_clear()
            .envs(kit.environment(way))
            .envs([("USER", &self.name), ("LOGNAME", &self.name)])
            .envs([("HOME", &self.home), ("XDG_RUNTIME_DIR", &self.runtime)])
            .env("FLATPAK_SYSTEM_DIR", apps)
            .env("LANG", "C.UTF-8")
            .env("XDG_CURRENT_DESKTOP", "sway")
            .env("XDG_SESSION_TYPE", "wayland")
            .stdin(Stdio::null());
        Ok(command)
    }

    /// Lets it write a file that is there afterwards.
    pub fn own(&self, folder: &Path) -> std::io::Result<()> {
        chown(folder, Some(self.id), Some(self.id))
    }
}
