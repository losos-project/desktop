//! The files libvirt kept its machines in.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::{Error, Name, Result};

/// What libvirt kept.
#[derive(Clone, Debug)]
pub struct Libvirt {
    definitions: PathBuf,
    ran: PathBuf,
}

impl Default for Libvirt {
    fn default() -> Libvirt {
        Libvirt {
            definitions: "/var/lib/libvirt/qemu".into(),
            ran: "/var/lib/libvirt/libvirt-guests".into(),
        }
    }
}

impl Libvirt {
    /// What it kept in these places: its folder of definitions, and where it
    /// was noted which machines ran when the computer was turned off.
    #[must_use]
    pub fn at(definitions: PathBuf, ran: PathBuf) -> Libvirt {
        Libvirt { definitions, ran }
    }

    /// Its folder of definitions.
    #[must_use]
    pub fn definitions(&self) -> &Path {
        &self.definitions
    }

    /// Where it was noted which machines ran.
    #[must_use]
    pub fn guests(&self) -> &Path {
        &self.ran
    }

    /// The definitions, by their machines' names.
    ///
    /// # Errors
    /// The folder is not readable.
    pub fn machines(&self) -> Result<Vec<(Name, String)>> {
        let what = || Error::file(self.definitions.display());
        let entries = match fs::read_dir(&self.definitions) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(what())?,
        };
        let mut machines = Vec::new();
        for entry in entries {
            let path = entry.map_err(what())?.path();
            let name = path.file_stem().and_then(|name| name.to_str());
            if let Some(name) = name
                && path.extension().is_some_and(|extension| extension == "xml")
                && path.is_file()
            {
                let xml = fs::read_to_string(&path).map_err(Error::file(path.display()))?;
                machines.push((Name::new(name)?, xml));
            }
        }
        machines.sort();
        Ok(machines)
    }

    /// Whether libvirt started the machine `name` with the computer.
    pub(super) fn starts(&self, name: &Name) -> bool {
        let link = format!("autostart/{}.xml", name.text());
        fs::symlink_metadata(self.definitions.join(link)).is_ok()
    }

    /// Whether the machine with this UUID ran when the computer was turned off.
    pub(super) fn ran(&self, uuid: Option<&str>) -> bool {
        let ran = fs::read_to_string(&self.ran).unwrap_or_default();
        uuid.is_some_and(|uuid| ran.split_whitespace().any(|one| one == uuid))
    }

    /// Has libvirt no longer start the machine `name`, with this UUID, when
    /// the computer starts.
    pub(super) fn rest(&self, name: &Name, uuid: Option<&str>) -> Result<()> {
        if let Some(uuid) = uuid.filter(|&uuid| self.ran(Some(uuid))) {
            let what = || Error::file(self.ran.display());
            let ran = fs::read_to_string(&self.ran).map_err(what())?;
            fs::write(&self.ran, ran.replace(uuid, "")).map_err(what())?;
        }
        Libvirt::delete(&self.definitions.join("autostart"), name)
    }

    /// Forgets the machine `name`, once it was removed here.
    ///
    /// # Errors
    /// Its definition could not be deleted.
    pub fn forget(&self, name: &Name) -> Result<()> {
        self.rest(name, None)?;
        Libvirt::delete(&self.definitions, name)
    }

    fn delete(folder: &Path, name: &Name) -> Result<()> {
        let path = folder.join(format!("{}.xml", name.text()));
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(Error::File(path.display().to_string(), error))
            }
            _ => Ok(()),
        }
    }
}
