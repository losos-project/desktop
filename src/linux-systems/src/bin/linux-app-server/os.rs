//! The system this runs in: Ubuntu, Fedora, or one much like them.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// What differs between them, which is what installs a package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Os {
    /// Has `.deb` packages.
    Debian,
    /// Has `.rpm` packages.
    Fedora,
}

impl Os {
    fn here() -> Self {
        if Path::new("/usr/bin/apt-get").exists() {
            Self::Debian
        } else {
            Self::Fedora
        }
    }

    /// The system's name to people.
    pub fn name() -> String {
        let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
        Self::named(&release).unwrap_or_else(|| "Linux".to_owned())
    }

    fn named(release: &str) -> Option<String> {
        let name = release
            .lines()
            .find_map(|line| line.strip_prefix("NAME="))?;
        let name = name.trim_matches('"');
        Some(name.strip_suffix(" Linux").unwrap_or(name).to_owned())
    }

    pub fn home() -> PathBuf {
        env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
    }

    /// Where apps and icons are, the person's own first.
    pub fn data_folders() -> Vec<PathBuf> {
        let folders = env::var_os("XDG_DATA_DIRS").unwrap_or_default();
        let own = Self::home().join(".local/share");
        [own]
            .into_iter()
            .chain(env::split_paths(&folders))
            .collect()
    }

    /// Whether there is a `program`, by its path or its name.
    pub fn has_program(program: &str) -> bool {
        let folders = env::var_os("PATH").unwrap_or_default();
        // Joining a path that begins at the root leaves it as it is.
        env::split_paths(&folders).any(|folder| folder.join(program).is_file())
    }

    /// Installs `package` and what it needs, and then the file has done its
    /// part.
    pub fn install(package: &Path) -> Result<(), String> {
        let installed = Self::here().installer().arg(package).output();
        // A package that did not fit in here takes no room either.
        let _ = fs::remove_file(package);
        let installed = installed.map_err(|why| why.to_string())?;
        let said = String::from_utf8_lossy(&installed.stderr);
        eprintln!("{said}");
        installed
            .status
            .success()
            .then_some(())
            .ok_or_else(|| Self::reason(&said))
    }

    fn installer(self) -> Command {
        let mut command = Command::new("sudo");
        command.stdin(Stdio::null()).arg("-n");
        match self {
            // Its own updates may be at work.
            Self::Debian => command
                .args(["DEBIAN_FRONTEND=noninteractive", "apt-get", "install"])
                .args(["--yes", "--option", "DPkg::Lock::Timeout=600", "--"]),
            Self::Fedora => command.args(["dnf", "install", "--assumeyes", "--"]),
        };
        command
    }

    /// Why a package was not installed, from what its installer said last.
    fn reason(said: &str) -> String {
        let lines = || said.lines().map(str::trim).filter(|line| !line.is_empty());
        let error = lines().rev().find_map(|line| line.strip_prefix("E: "));
        error
            .or_else(|| lines().next_back())
            .unwrap_or("its installer failed")
            .to_owned()
    }
}

#[cfg(test)]
mod tests;
