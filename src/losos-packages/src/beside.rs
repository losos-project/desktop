//! What an installer needs beside its own file: a program on a disc reads the
//! rest of the disc, and one in a folder the rest of that.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Where a Windows program is opened from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Beside {
    /// It is all in one file, which goes to Windows alone.
    Nothing,
    /// Windows sees it where it is, by this path.
    Shared(String),
    /// Its folder goes to Windows whole, with the program at this path in it.
    Folder { folder: PathBuf, program: String },
}

impl Beside {
    /// Told from where the file is, and from what is mounted, as in
    /// `/proc/self/mounts`.
    pub fn of(file: &Path, home: &Path, mounts: &str) -> Self {
        let above = file.parent().filter(|above| *above != home);
        let Some(above) = above else {
            return Self::Nothing;
        };
        if let Ok(inner) = above.strip_prefix(home) {
            // Downloads that have nothing to do with each other.
            let is_heap = inner.components().count() == 1;
            return match inner
                .to_str()
                .zip(file.file_name().and_then(|name| name.to_str()))
            {
                Some((inner, name)) if !is_heap && Self::has_others(above, file) => {
                    let inner = inner.replace('/', "\\");
                    Self::Shared(format!(r"\\host.lan\Data\{inner}\{name}"))
                }
                _ => Self::Nothing,
            };
        }
        let Some(volume) = Self::volume(file) else {
            return Self::Nothing;
        };
        let is_disc = Self::is_read_only(&volume, mounts) || Self::starts_itself(&volume);
        let folder = if is_disc { volume } else { above.to_owned() };
        if !is_disc && Self::volume(file).as_ref() == Some(&folder) {
            // The person's stick has more on it than this program.
            return Self::Nothing;
        }
        let program = file.strip_prefix(&folder).ok().and_then(Path::to_str);
        program.map_or(Self::Nothing, |program| Self::Folder {
            program: program.replace('/', "\\"),
            folder: folder.clone(),
        })
    }

    /// The drive that a file is on, at `/run/media/<user>/<name>`.
    fn volume(file: &Path) -> Option<PathBuf> {
        let mut parts = file.strip_prefix("/run/media").ok()?.components();
        let (user, name) = (parts.next()?, parts.next()?);
        parts.next()?;
        Some(Path::new("/run/media").join(user).join(name))
    }

    fn has_others(folder: &Path, file: &Path) -> bool {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).any(|path| path != file)
    }

    fn is_read_only(volume: &Path, mounts: &str) -> bool {
        // The kernel writes a space in a path as `\040`.
        let volume = volume.to_string_lossy().replace(' ', "\\040");
        mounts.lines().any(|line| {
            let mut fields = line.split(' ').skip(1);
            let is_it = fields.next() == Some(&volume);
            is_it
                && fields
                    .nth(1)
                    .is_some_and(|how| how.split(',').any(|one| one == "ro"))
        })
    }

    /// Whether the drive says what Windows should start from it.
    fn starts_itself(volume: &Path) -> bool {
        let entries = fs::read_dir(volume).into_iter().flatten().flatten();
        let mut names = entries.map(|entry| entry.file_name());
        names.any(|name| name.eq_ignore_ascii_case("autorun.inf"))
    }
}

#[cfg(test)]
mod tests;
