//! Where a person finds an open drive.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use miette::{bail, miette, Result};

/// The folder that losos-files-host mounts a volume at.
#[derive(Debug)]
pub struct Folder(PathBuf);

impl Folder {
    /// The one of the volume `name`, which is the machine's word.
    ///
    /// # Errors
    /// Nobody is signed in, or it is no name of a folder.
    pub fn of(name: &str) -> Result<Self> {
        let user = std::env::var_os("USER").ok_or_else(|| miette!("nobody is signed in"))?;
        if !losos_filesd::valid_name(name) {
            bail!("the files machine says {name:?}, which is no name");
        }
        Ok(Self(Path::new("/run/media").join(user).join(name)))
    }

    /// Waits for it to be there.
    ///
    /// # Errors
    /// It does not come: somebody else is at the screen, for one.
    pub fn wait(self) -> Result<PathBuf> {
        for _ in 0..120 {
            if self.is_mounted() {
                return Ok(self.0);
            }
            thread::sleep(Duration::from_millis(500));
        }
        bail!(
            "{} was opened, but not for this person",
            self.0.file_name().unwrap_or_default().display()
        );
    }

    /// Whether something is mounted there, asked of the kernel's list and
    /// not of the folder, which waits for the machine.
    fn is_mounted(&self) -> bool {
        let at = self
            .0
            .to_string_lossy()
            .replace('\\', "\\134")
            .replace(' ', "\\040");
        std::fs::read_to_string("/proc/self/mounts")
            .unwrap_or_default()
            .lines()
            .any(|line| line.split(' ').nth(1) == Some(&at))
    }
}
