//! iDroid's own programs for inside the systems, as its release has them
//! (apple-systems/guest.nix).

use std::{
    fs, io,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

/// The folder they are in.
pub struct Helpers(PathBuf);

impl Helpers {
    pub fn find() -> Result<Self, String> {
        std::env::var_os("APPLE_SYSTEMS_GUEST")
            .map(|folder| Self(folder.into()))
            .ok_or_else(|| "APPLE_SYSTEMS_GUEST is not set".to_owned())
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Copies each folder to where the system at `root` looks for it.
    pub fn place<const N: usize>(
        &self,
        root: &Path,
        folders: [(&str, &str); N],
    ) -> Result<(), String> {
        folders.into_iter().try_for_each(|(from, to)| {
            Self::copy(&self.path(from), &root.join(to)).map_err(|error| format!("{from}: {error}"))
        })
    }

    /// Copies a folder's files over the ones there. Each is written beside
    /// its place first, so that one cut short is never half there.
    fn copy(from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let place = to.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                Self::copy(&entry.path(), &place)?;
                continue;
            }
            let mut name = entry.file_name();
            name.push(".new");
            let new = to.join(name);
            let bytes = fs::read(entry.path())?;
            fs::write(&new, &bytes)?;
            let mode = if Self::is_program(&bytes) {
                0o755
            } else {
                0o644
            };
            fs::set_permissions(&new, fs::Permissions::from_mode(mode))?;
            fs::rename(&new, &place)?;
        }
        Ok(())
    }

    /// Whether a file is Mach-O, for one processor or several.
    fn is_program(bytes: &[u8]) -> bool {
        bytes.starts_with(&[0xCF, 0xFA, 0xED, 0xFE]) || bytes.starts_with(&[0xCA, 0xFE, 0xBA, 0xBE])
    }
}

#[cfg(test)]
mod tests;
