//! A folder that goes into a system whole, such as a disc for the installer
//! on it. Nothing of it comes back.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use losos_words::t;

use crate::{lock::Lock, mount::Mount, places::Places, system::System};

/// The system it goes to, and where its folder is.
#[derive(Debug)]
pub struct Parcel {
    places: Places,
    system: System,
    mount: Mount,
}

impl Parcel {
    pub fn to(system: System, places: &Places) -> Self {
        Self {
            places: places.clone(),
            system,
            mount: Mount::of(system, places),
        }
    }

    /// Copies `from` into Downloads there, and gives its path there.
    pub fn put(&self, from: &Path) -> Result<String, String> {
        self.mount.turn_on()?;
        let downloads = self.mount.home()?.join("Downloads");
        let to = downloads.join(Mount::name_there(from));
        let failed = |why: io::Error| format!("{}: {why}", self.system.name());
        // The system must not fall asleep half way.
        let number = std::process::id().to_string();
        let lock = Lock::take(self.system, &number, &self.places).map_err(failed)?;
        lock.iter().for_each(Lock::stay);
        fs::create_dir_all(&downloads).map_err(failed)?;
        Self::copy(from, &to).map_err(failed)?;
        let there = self.mount.path_there(&to);
        there.ok_or_else(|| {
            t!(
                "%{path} is no name in %{system}",
                path = to.display(),
                system = self.system.name()
            )
        })
    }

    /// Copies a file, or a folder with all that is in it. A link is left out,
    /// as it could lead to anything of the person's.
    fn copy(from: &Path, to: &Path) -> io::Result<()> {
        let mut left: Vec<(PathBuf, PathBuf)> = vec![(from.to_owned(), to.to_owned())];
        while let Some((from, to)) = left.pop() {
            let kind = fs::symlink_metadata(&from)?.file_type();
            if kind.is_file() {
                io::copy(&mut File::open(&from)?, &mut File::create(&to)?)?;
            } else if kind.is_dir() {
                fs::create_dir_all(&to)?;
                for entry in fs::read_dir(&from)? {
                    let path = entry?.path();
                    let there = to.join(Mount::name_there(&path));
                    left.push((path, there));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
