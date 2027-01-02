//! A folder of LosOS's among an app's files, for one run of the app.

use std::fs::{self, DirEntry, File};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result, bail};
use rustix::fs::{Mode, OFlags, open};
use rustix::mount::{UnmountFlags, mount_bind_recursive, unmount};

use crate::inside::Inside;

/// Nobody may write where apps are installed. Within the namespaces of
/// [`Inside`], a folder in memory goes over the one that is to have one more,
/// with all that was there mounted in it again.
#[derive(Debug)]
pub struct Graft;

impl Graft {
    /// Shows `own` at `place`, which the app may have as an empty folder or
    /// not at all. What the app itself has there stays, unless it is an empty
    /// file: Firefox keeps its folder with a `.placeholder`.
    pub fn put(own: &Path, place: &Path) -> Result<()> {
        let there = place
            .ancestors()
            .find(|folder| folder.symlink_metadata().is_ok());
        let Some(there) = there else {
            bail!("there is no {}", place.display());
        };
        let entries = Self::entries(there)?;
        if there != place {
            Self::widen(there, &entries)?;
            fs::create_dir_all(place).into_diagnostic()?;
        } else if !entries.iter().all(Self::is_blank) {
            bail!("the app has a {} of its own", place.display());
        }
        Inside::show(own, place)
    }

    fn entries(folder: &Path) -> Result<Vec<DirEntry>> {
        // A link could lead out of the app.
        let kind = folder.symlink_metadata().into_diagnostic()?;
        if !kind.is_dir() {
            bail!("{} is no folder", folder.display());
        }
        let entries = fs::read_dir(folder).and_then(Iterator::collect);
        entries
            .into_diagnostic()
            .wrap_err_with(|| format!("reading {}", folder.display()))
    }

    fn is_blank(entry: &DirEntry) -> bool {
        let about = entry.metadata();
        about.is_ok_and(|about| about.is_file() && about.len() == 0)
    }

    /// Makes `folder`, which has `entries`, one that can be written to.
    fn widen(folder: &Path, entries: &[DirEntry]) -> Result<()> {
        // It leads to the folder below once the other is mounted over it.
        let flags = OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let below = open(folder, flags, Mode::empty()).into_diagnostic()?;
        let from = PathBuf::from(format!("/proc/self/fd/{}", below.as_raw_fd()));
        Inside::empty(folder, c"mode=0755")?;
        for entry in entries {
            if let Err(error) = Self::bring(entry, &from, folder) {
                // The app starts as it is, rather than without some of it.
                unmount(folder, UnmountFlags::DETACH).into_diagnostic()?;
                return Err(error);
            }
        }
        Ok(())
    }

    fn bring(entry: &DirEntry, from: &Path, to: &Path) -> Result<()> {
        let kind = entry.file_type().into_diagnostic()?;
        let (from, to) = (from.join(entry.file_name()), to.join(entry.file_name()));
        if kind.is_symlink() {
            let target = fs::read_link(from).into_diagnostic()?;
            return std::os::unix::fs::symlink(target, to).into_diagnostic();
        }
        if kind.is_dir() {
            fs::create_dir(&to).into_diagnostic()?;
        } else {
            File::create(&to).into_diagnostic()?;
        }
        mount_bind_recursive(&from, &to)
            .into_diagnostic()
            .wrap_err_with(|| format!("mounting {}", to.display()))
    }
}

#[cfg(test)]
mod tests;
