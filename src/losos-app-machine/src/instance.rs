//! One running app, as the host knows it.

use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use crate::names::AppId;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::port::Port;

/// The folders of one running app: the machine's own, and the one Flatpak
/// keeps for each instance, where the portals look an app up. Both are in
/// the person's runtime folder and go when this is dropped.
#[derive(Debug)]
pub struct Instance {
    pub id: String,
    machine: PathBuf,
    flatpak: PathBuf,
}

impl Instance {
    /// For `app`, which later starts of it then find ([`Self::running`]).
    pub fn create(person: &Person, app: &AppId) -> Result<Self> {
        let instance = Self::unlisted(person)?;
        std::fs::write(instance.machine.join("app"), app.as_str()).into_diagnostic()?;
        Ok(instance)
    }

    /// The same, of which no later start knows.
    pub fn unlisted(person: &Person) -> Result<Self> {
        // The launcher's process number: no two run with the same one, and a
        // folder left by one that was killed is an earlier one's.
        let id = std::process::id().to_string();
        let instance = Self {
            machine: person.runtime.join("losos-app-machine").join(&id),
            flatpak: person.runtime.join(".flatpak").join(&id),
            id,
        };
        instance.remove();
        for left in Self::left(person) {
            Self::forget(person, left);
        }
        Self::make(&instance.sockets())?;
        Ok(instance)
    }

    /// Tells the portals of an app in a machine, which has no sandbox here
    /// for Flatpak to tell them of.
    pub fn tell_portals(&self, app: &AppId, permissions: &Permissions) -> Result<()> {
        Self::make(&self.flatpak)?;
        // The lock `flatpak` takes to see whether an instance still runs.
        std::fs::write(self.lock(), "").into_diagnostic()?;
        let info = format!(
            "[Application]\nname={app}\n\n[Instance]\ninstance-id={}\nsession-bus-proxy=true\n\n{}",
            self.id, permissions.text
        );
        std::fs::write(self.info(), info).into_diagnostic()
    }

    fn make(folder: &Path) -> Result<()> {
        std::fs::create_dir_all(folder)
            .into_diagnostic()
            .wrap_err_with(|| format!("making {}", folder.display()))
    }

    /// What the machine sees as `/`, before anything is mounted on it.
    pub fn root(&self) -> PathBuf {
        self.machine.join("root")
    }

    /// What the machine's container has for `/sys`, with a graphics card.
    pub fn card(&self) -> PathBuf {
        self.machine.join("card")
    }

    /// What an app has for `folder` when none of it is to stay.
    pub fn thrown_away(&self, folder: &str) -> PathBuf {
        self.machine.join("thrown-away").join(folder)
    }

    /// The folder of the sockets the machine's ports lead to.
    pub fn sockets(&self) -> PathBuf {
        self.machine.join("sockets")
    }

    pub fn socket(&self, port: Port) -> PathBuf {
        self.sockets().join(port.socket())
    }

    /// Where an app without a machine waits for its network ([`crate::network`]).
    pub fn door(&self) -> PathBuf {
        self.machine.join("door")
    }

    /// Where `pasta` leaves its process number, for an app that waits.
    pub fn pasta(&self) -> PathBuf {
        self.machine.join("pasta.pid")
    }

    /// The same, of another launcher's instance.
    pub fn pasta_of(person: &Person, launcher: u32) -> PathBuf {
        Self::folder_of(person, launcher).join("pasta.pid")
    }

    pub fn folder(&self) -> &Path {
        &self.machine
    }

    pub fn folder_of(person: &Person, launcher: u32) -> PathBuf {
        let machines = person.runtime.join("losos-app-machine");
        machines.join(launcher.to_string())
    }

    pub fn lock(&self) -> PathBuf {
        self.flatpak.join(".ref")
    }

    pub fn info(&self) -> PathBuf {
        self.flatpak.join("info")
    }

    /// Where bubblewrap writes which process holds the app's name.
    pub fn sandbox(&self) -> PathBuf {
        self.flatpak.join("bwrapinfo.json")
    }

    /// The running instances of `app`: their launchers' process numbers.
    pub fn running(person: &Person, app: &AppId) -> Vec<u32> {
        let folders = std::fs::read_dir(person.runtime.join("losos-app-machine"));
        let id = |entry: std::io::Result<std::fs::DirEntry>| {
            let entry = entry.ok()?;
            let id: u32 = entry.file_name().to_str()?.parse().ok()?;
            let name = std::fs::read_to_string(entry.path().join("app")).ok()?;
            let runs = Path::new("/proc").join(id.to_string()).exists();
            (runs && name == app.as_str()).then_some(id)
        };
        folders.into_iter().flatten().filter_map(id).collect()
    }

    /// Launchers that were killed, and could not clear their folders away.
    fn left(person: &Person) -> Vec<u32> {
        let folders = std::fs::read_dir(person.runtime.join("losos-app-machine"));
        let id = |entry: std::io::Result<std::fs::DirEntry>| {
            let id: u32 = entry.ok()?.file_name().to_str()?.parse().ok()?;
            let runs = Path::new("/proc").join(id.to_string()).exists();
            (!runs).then_some(id)
        };
        folders.into_iter().flatten().filter_map(id).collect()
    }

    /// The folders of `id`, for one that was killed and left them.
    pub fn forget(person: &Person, id: u32) {
        let id = id.to_string();
        for parent in ["losos-app-machine", ".flatpak"] {
            Self::remove_folder(&person.runtime.join(parent).join(&id));
        }
    }

    fn remove(&self) {
        for folder in [&self.machine, &self.flatpak] {
            Self::remove_folder(folder);
        }
    }

    fn remove_folder(folder: &Path) {
        if let Err(error) = std::fs::remove_dir_all(folder)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(folder = %folder.display(), %error, "cannot remove an app's folder");
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.remove();
    }
}
