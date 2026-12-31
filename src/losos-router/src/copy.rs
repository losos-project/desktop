//! One document, here and as a copy in a system, and bringing changes back.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use crate::stamp::Stamp;

/// The two files, and how each was when they were the same.
#[derive(Debug)]
pub struct Copy {
    here: PathBuf,
    there: PathBuf,
    was_here: Option<Stamp>,
    was_there: Option<Stamp>,
    /// A change there that may not be over yet.
    coming: Option<Stamp>,
}

/// What a look at the copy found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Seen {
    Same,
    /// It is being written.
    Changing,
    Brought,
    /// The original was changed as well, so the copy is in a file of its own.
    BroughtBeside(PathBuf),
}

impl Copy {
    /// Puts a copy of `here` in the system, at `there`.
    pub fn put(here: &Path, there: &Path) -> io::Result<Self> {
        let was_here = Stamp::of(here);
        io::copy(&mut File::open(here)?, &mut File::create(there)?)?;
        Ok(Self {
            here: here.to_owned(),
            there: there.to_owned(),
            was_here,
            was_there: Stamp::of(there),
            coming: None,
        })
    }

    /// Brings the copy back if a program there saved it. It counts as saved
    /// once it looks the same twice in a row. `system` is what the system is
    /// called.
    pub fn look(&mut self, system: &str) -> io::Result<Seen> {
        // Many programs save to a new file and give it the old one's name,
        // so for a moment there may be none.
        let Some(now) = Stamp::of(&self.there) else {
            return Ok(Seen::Changing);
        };
        if self.was_there == Some(now) {
            self.coming = None;
            return Ok(Seen::Same);
        }
        if self.coming != Some(now) {
            self.coming = Some(now);
            return Ok(Seen::Changing);
        }
        let is_untouched = self.was_here == Stamp::of(&self.here) || !self.here.exists();
        let target = if is_untouched {
            self.here.clone()
        } else {
            Self::beside(&self.here, system)
        };
        if !self.bring(&target, now)? {
            self.coming = None;
            return Ok(Seen::Changing);
        }
        self.was_there = Some(now);
        self.was_here = Stamp::of(&target);
        self.here.clone_from(&target);
        self.coming = None;
        Ok(if is_untouched {
            Seen::Brought
        } else {
            Seen::BroughtBeside(target)
        })
    }

    /// Writes a new file and gives it the name of the old one, so that the
    /// old one is whole until the new one is. False if the copy changed
    /// meanwhile.
    fn bring(&self, target: &Path, now: Stamp) -> io::Result<bool> {
        let name = target.file_name().unwrap_or_default().to_string_lossy();
        let new = target.with_file_name(format!(".{name}.losos-router"));
        let bring = || {
            let mut file = File::create(&new)?;
            let size = io::copy(&mut File::open(&self.there)?, &mut file)?;
            if size != now.size() || Stamp::of(&self.there) != Some(now) {
                return Ok(false);
            }
            if let Ok(old) = fs::metadata(&self.here) {
                file.set_permissions(old.permissions())?;
            }
            file.sync_all()?;
            fs::rename(&new, target)?;
            Ok(true)
        };
        let brought = bring();
        if !matches!(brought, Ok(true)) {
            let _ = fs::remove_file(&new);
        }
        brought
    }

    /// The first free name such as `Report (from Windows).docx`.
    fn beside(path: &Path, system: &str) -> PathBuf {
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let ending = path.extension().map_or_else(String::new, |ending| {
            format!(".{}", ending.to_string_lossy())
        });
        let names = (1..).map(|number| match number {
            1 => format!("{stem} (from {system}){ending}"),
            _ => format!("{stem} (from {system} {number}){ending}"),
        });
        names
            .map(|name| path.with_file_name(name))
            .find(|path| !path.exists())
            .unwrap_or_else(|| path.to_owned())
    }

    pub fn here(&self) -> &Path {
        &self.here
    }

    pub fn there(&self) -> &Path {
        &self.there
    }
}

#[cfg(test)]
mod tests;
