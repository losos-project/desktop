//! The machines' disks: files that only root may open, in one folder.

use std::{
    fs,
    io::{self, Read, Seek, SeekFrom, Write},
    os::{
        fd::OwnedFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

use rustix::fs::{CWD, RenameFlags, renameat_with};

use crate::{
    Error, Result,
    definition::{Image, Place},
    host::Tool,
};

/// The folder with the machines' disks.
#[derive(Clone, Debug)]
pub struct Volumes {
    folder: PathBuf,
}

impl Default for Volumes {
    fn default() -> Volumes {
        Volumes::under(Path::new(Place::volumes()))
    }
}

impl Volumes {
    /// How much is copied at a time, and the smallest hole that is kept one.
    const fn piece() -> usize {
        64 << 10
    }

    /// The disks in `folder`.
    #[must_use]
    pub fn under(folder: &Path) -> Volumes {
        Volumes {
            folder: folder.to_owned(),
        }
    }

    /// The disks there are, and how many bytes each takes up.
    ///
    /// # Errors
    /// The folder is not readable.
    pub fn list(&self) -> Result<Vec<(String, u64)>> {
        let what = || Error::file(self.folder.display());
        let mut volumes = Vec::new();
        for entry in self.made()?.read_dir().map_err(what())? {
            let entry = entry.map_err(what())?;
            let metadata = entry.metadata().map_err(what())?;
            if let Some(name) = entry.file_name().to_str()
                && metadata.is_file()
                && !name.starts_with('.')
            {
                volumes.push((name.to_owned(), metadata.blocks() * 512));
            }
        }
        volumes.sort();
        Ok(volumes)
    }

    /// Makes the disk `name`, of `bytes`, over the disk `under` if there is
    /// one. What is under it is not looked into: a machine wrote it, maybe.
    ///
    /// # Errors
    /// There is one of that name, or none to lay it over.
    pub fn create(&self, name: &str, bytes: u64, under: Option<(&str, Image)>) -> Result<()> {
        let new = self.new_file(name)?;
        let path = new.display().to_string();
        let size = bytes.to_string();
        let mut arguments = vec!["create", "-q", "-f", "qcow2"];
        let below;
        if let Some((under, image)) = under {
            below = self.path(under)?;
            if !below.is_file() {
                return Err(Error::Conflict(format!("there is no disk {under}")));
            }
            let below = below.to_str().unwrap_or_default();
            arguments.extend(["-u", "-b", below, "-F", image.name()]);
        }
        arguments.extend([path.as_str(), size.as_str()]);
        let made = Tool::run("qemu-img", &arguments);
        self.keep(&new, name, made.map(drop))
    }

    /// Makes the disk `name` from what `from` holds, with its holes.
    ///
    /// # Errors
    /// There is one of that name, or the copy failed.
    pub fn import(&self, name: &str, from: OwnedFd) -> Result<()> {
        let mut from = fs::File::from(from);
        let kind = from.metadata().map_err(Error::file(name))?;
        if !kind.is_file() {
            return Err(Error::Conflict("a disk is made from a file".to_owned()));
        }
        let new = self.new_file(name)?;
        let copied = Volumes::copy(&mut from, &new).map_err(Error::file(new.display()));
        self.keep(&new, name, copied)
    }

    /// Deletes the disk `name`.
    ///
    /// # Errors
    /// There is none.
    pub fn delete(&self, name: &str) -> Result<()> {
        let path = self.path(name)?;
        fs::remove_file(&path).map_err(Error::file(path.display()))
    }

    /// Where the disk `name` is.
    pub(crate) fn path(&self, name: &str) -> Result<PathBuf> {
        match Place::volume(name)? {
            Place::Volume(name) => Ok(self.folder.join(name)),
            Place::File(_) | Place::Block(_) => Err(Error::Name(name.to_owned())),
        }
    }

    fn made(&self) -> Result<&Path> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o711)
            .create(&self.folder)
            .map_err(Error::file(self.folder.display()))?;
        Ok(&self.folder)
    }

    /// An empty file to become the disk `name` once it is whole.
    fn new_file(&self, name: &str) -> Result<PathBuf> {
        if self.path(name)?.exists() {
            return Err(Error::Conflict(format!("there is a disk {name} already")));
        }
        let new = self.made()?.join(format!(".{name}.new"));
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&new)
            .map_err(Error::file(new.display()))?;
        Ok(new)
    }

    fn keep(&self, new: &Path, name: &str, made: Result<()>) -> Result<()> {
        let path = self.path(name)?;
        let kept = made.and_then(|()| {
            renameat_with(CWD, new, CWD, &path, RenameFlags::NOREPLACE)
                .map_err(|error| Error::File(path.display().to_string(), error.into()))
        });
        if kept.is_err() {
            let _ = fs::remove_file(new);
        }
        kept
    }

    fn copy(from: &mut fs::File, to: &Path) -> io::Result<()> {
        let mut to = fs::OpenOptions::new().write(true).open(to)?;
        let mut piece = vec![0; Volumes::piece()];
        let mut length = 0;
        from.seek(SeekFrom::Start(0))?;
        loop {
            let mut filled = 0;
            while filled < piece.len() {
                match from.read(&mut piece[filled..])? {
                    0 => break,
                    read => filled += read,
                }
            }
            if filled == 0 {
                break;
            }
            length += filled as u64;
            if piece[..filled].iter().any(|&byte| byte != 0) {
                to.write_all(&piece[..filled])?;
            } else {
                to.seek(SeekFrom::Start(length))?;
            }
        }
        to.set_len(length)?;
        to.sync_all()
    }
}
