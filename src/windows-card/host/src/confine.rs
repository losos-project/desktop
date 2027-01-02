use std::ffi::OsString;
use std::path::{Path, PathBuf};

use landlock::{
    ABI, Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreatedAttr, Scope,
};
use miette::{IntoDiagnostic, Result};
use tracing::warn;

/// What this process and the renderer's processes can still open once
/// Windows is connected: its programs' commands reach the card's driver, and
/// a hole in that must not lead to the person's files.
#[derive(Debug)]
pub struct Confine {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
    /// The folder of derisk's settings, with the person's choice.
    settings: Option<PathBuf>,
}

impl Confine {
    /// The programs, the drivers and what they ask of the kernel; the card,
    /// the driver's own cache, and the person's choice.
    pub fn new(driver: Option<OsString>) -> Self {
        let mut read: Vec<PathBuf> = ["/nix/store", "/run/opengl-driver", "/etc", "/proc", "/sys"]
            .map(Into::into)
            .into();
        // One that was named by hand can be anywhere.
        read.extend(driver.map(PathBuf::from));
        let mut write: Vec<PathBuf> = ["/dev/dri", "/dev/null"].map(Into::into).into();
        write.extend(Self::nvidia(Path::new("/dev")));
        write.extend(std::env::var_os("CACHE_DIRECTORY").map(PathBuf::from));
        let settings = Self::home("XDG_CONFIG_HOME", ".config").map(|home| home.join("derisk"));
        Self {
            read,
            write,
            settings,
        }
    }

    fn home(name: &str, otherwise: &str) -> Option<PathBuf> {
        std::env::var_os(name)
            .map(PathBuf::from)
            .or_else(|| Some(std::env::home_dir()?.join(otherwise)))
    }

    /// Nothing else can be opened from here on. A path that is not there is
    /// left out, and so is what an older kernel cannot forbid.
    ///
    /// # Errors
    /// If the kernel refuses the rules.
    pub fn enforce(self) -> Result<()> {
        // Not a unit's `ProtectHome=`: that makes a user namespace, from which
        // QEMU's memory cannot be opened.
        let abi = ABI::V6;
        // A rule needs the folder to be there, and the person may choose for
        // the first time while Windows runs.
        if let Some(settings) = &self.settings
            && let Err(error) = std::fs::create_dir_all(settings)
        {
            warn!(%error, "no folder for the settings, so a new choice is not seen");
        }
        let mut rules = Ruleset::default()
            .set_compatibility(CompatLevel::BestEffort)
            .handle_access(AccessFs::from_all(abi))
            .into_diagnostic()?
            .scope(Scope::from_all(abi))
            .into_diagnostic()?
            .create()
            .into_diagnostic()?;
        let read = self
            .read
            .iter()
            .chain(&self.settings)
            .map(|path| (path, AccessFs::from_read(abi)));
        let write = self
            .write
            .iter()
            .map(|path| (path, AccessFs::from_all(abi)));
        for (path, access) in read.chain(write) {
            if let Ok(file) = PathFd::new(path) {
                rules = rules
                    .add_rule(PathBeneath::new(file, access))
                    .into_diagnostic()?;
            }
        }
        rules.restrict_self().into_diagnostic()?;
        Ok(())
    }

    /// What NVIDIA's own driver draws through, beside the card's node: one
    /// device for all its cards, and one for each.
    fn nvidia(devices: &Path) -> Vec<PathBuf> {
        let devices = std::fs::read_dir(devices).into_iter().flatten().flatten();
        devices
            .filter(|device| {
                let name = device.file_name();
                let which = name.to_str().and_then(|name| name.strip_prefix("nvidia"));
                which.is_some_and(|which| which == "ctl" || which.parse::<u32>().is_ok())
            })
            .map(|device| device.path())
            .collect()
    }
}

#[cfg(test)]
mod tests;
