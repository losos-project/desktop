//! Apps for macOS from a disk image: `fwprep` takes them out of it into the
//! person's Downloads there, and runs nothing of it.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use losos_words::t;

use crate::places::Places;

/// The Downloads of the account that `fwprep` makes.
pub struct MacApps {
    home: PathBuf,
    root: PathBuf,
}

impl MacApps {
    pub fn of(places: &Places) -> Self {
        Self {
            home: places.data().to_owned(),
            root: places.root(),
        }
    }

    /// Puts the apps in the `.dmg` at `file` into a folder of its name.
    pub fn install(&self, file: &Path) -> Result<(), String> {
        let name = file.file_name().ok_or(t!("that is not a file"))?;
        let inside = self.downloads()?.join(name);
        let failed = |error: io::Error| format!("{}: {error}", file.display());
        // Whatever has this name there already stays as it is.
        let mut copy = fs::File::create_new(&inside).map_err(failed)?;
        let unpacked = fs::File::open(file)
            .and_then(|mut image| io::copy(&mut image, &mut copy))
            .map_err(failed)
            .and_then(|_| {
                Command::new("fwprep")
                    .arg("mac-apps")
                    .arg(&self.home)
                    .arg(name)
                    .output()
                    .map_err(|error| format!("fwprep would not run: {error}"))
            });
        // The apps are out of it, or can't be.
        let _ = fs::remove_file(&inside);
        let unpacked = unpacked?;
        if unpacked.status.success() {
            return Ok(());
        }
        Err(Self::reason(&unpacked.stdout).to_owned())
    }

    /// Its folder. What runs in macOS may have put a link in its place, which
    /// must not lead anything out of the system.
    fn downloads(&self) -> Result<PathBuf, String> {
        let folder = self.root.join("Users/darwin/Downloads");
        let real = fs::canonicalize(&self.root)
            .and_then(|root| Ok((root, fs::canonicalize(&folder)?)))
            .map_err(|_| t!("macOS is not set up").to_owned())?;
        if real.1 == real.0.join("Users/darwin/Downloads") {
            Ok(real.1)
        } else {
            Err(t!("the Downloads folder in macOS is a link").to_owned())
        }
    }

    /// Why there are no apps, from the first line that `fwprep` says.
    fn reason(said: &[u8]) -> &'static str {
        match said.split(|byte| *byte == b'\n').next().unwrap_or_default() {
            b"dmg exists" => t!("Downloads in macOS has a folder of that name already"),
            b"dmg unsupported" => t!("that kind of disk image can't be opened"),
            b"dmg empty" => t!("there is no app in that disk image"),
            b"dmg space" => t!("the disk is full"),
            _ => t!("that is not a disk image with apps"),
        }
    }
}

#[cfg(test)]
mod tests;
