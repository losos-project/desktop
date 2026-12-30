use std::ffi::OsString;
use std::path::PathBuf;

use landlock::{
    ABI, Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreatedAttr, Scope,
};
use miette::{IntoDiagnostic, Result};

/// What this process and the renderer's processes can still open once
/// Windows is connected: its programs' commands reach the card's driver, and
/// a hole in that must not lead to the person's files.
#[derive(Debug)]
pub struct Confine {
    read: Vec<PathBuf>,
    write: Vec<PathBuf>,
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
        read.extend(Self::home("XDG_CONFIG_HOME", ".config").map(|config| config.join("derisk")));
        let mut write: Vec<PathBuf> = ["/dev/dri", "/dev/null"].map(Into::into).into();
        write.extend(std::env::var_os("CACHE_DIRECTORY").map(PathBuf::from));
        Self { read, write }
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
}

#[cfg(test)]
mod tests;
