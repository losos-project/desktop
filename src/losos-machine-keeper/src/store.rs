//! Where the machines' definitions are kept: a folder for each, which every
//! account may read, as everyone may see which machines there are.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use crate::{Error, Name, Result};

/// Something noted beside a machine's definition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Note {
    /// It starts with the computer.
    Autostart,
    /// It ran when the computer was turned off, and starts again with it.
    Resume,
    /// It was libvirt's, which may still have it when the computer goes back to
    /// an earlier version.
    Carried,
}

impl Note {
    fn file(self) -> &'static str {
        match self {
            Note::Autostart => "autostart",
            Note::Resume => "resume",
            Note::Carried => "carried",
        }
    }
}

/// Where the machines' definitions are kept.
#[derive(Clone, Debug)]
pub struct Store {
    folder: PathBuf,
}

impl Default for Store {
    fn default() -> Store {
        Store::under(Path::new("/var/lib/losos-machine-definitions"))
    }
}

impl Store {
    /// The definitions in `folder`.
    #[must_use]
    pub fn under(folder: &Path) -> Store {
        Store {
            folder: folder.to_owned(),
        }
    }

    /// The names of all machines.
    ///
    /// # Errors
    /// The folder is not readable.
    pub fn names(&self) -> Result<Vec<Name>> {
        let what = || Error::file(self.folder.display());
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(what())?,
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(what())?;
            if entry.path().join("machine.xml").is_file()
                && let Some(name) = entry.file_name().to_str()
            {
                names.push(Name::new(name)?);
            }
        }
        names.sort();
        Ok(names)
    }

    /// The definition of the machine `name`.
    ///
    /// # Errors
    /// There is none.
    pub fn read(&self, name: &Name) -> Result<String> {
        self.find(name)?
            .ok_or_else(|| Error::NoMachine(name.text().to_owned()))
    }

    /// The definition of the machine `name`, if there is one.
    ///
    /// # Errors
    /// It is not readable.
    pub fn find(&self, name: &Name) -> Result<Option<String>> {
        let file = self.of(name).join("machine.xml");
        match fs::read_to_string(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            read => read.map(Some).map_err(Error::file(file.display())),
        }
    }

    /// Keeps a definition, in place of the one before.
    ///
    /// # Errors
    /// It could not be written.
    pub fn write(&self, name: &Name, xml: &str) -> Result<()> {
        let folder = self.of(name);
        let what = || Error::file(folder.display());
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(&folder)
            .map_err(what())?;
        // Whole or not at all, also when the power goes.
        let new = folder.join("machine.xml.new");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o644)
            .open(&new)
            .map_err(what())?;
        file.write_all(xml.as_bytes()).map_err(what())?;
        file.sync_all().map_err(what())?;
        fs::rename(&new, folder.join("machine.xml")).map_err(what())
    }

    /// Forgets a machine.
    ///
    /// # Errors
    /// Its folder could not be deleted.
    pub fn forget(&self, name: &Name) -> Result<()> {
        let folder = self.of(name);
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            done => done.map_err(Error::file(folder.display())),
        }
    }

    /// Whether `note` is beside the machine's definition.
    #[must_use]
    pub fn has(&self, name: &Name, note: Note) -> bool {
        self.of(name).join(note.file()).exists()
    }

    /// Puts `note` beside a machine's definition, or takes it away.
    ///
    /// # Errors
    /// It could not be written or deleted.
    pub fn note(&self, name: &Name, note: Note, wanted: bool) -> Result<()> {
        let file = self.of(name).join(note.file());
        let done = if wanted {
            fs::write(&file, "")
        } else {
            match fs::remove_file(&file) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                done => done,
            }
        };
        done.map_err(Error::file(file.display()))
    }

    fn of(&self, name: &Name) -> PathBuf {
        self.folder.join(name.text())
    }
}
