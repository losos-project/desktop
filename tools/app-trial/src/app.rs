//! Where the apps are installed, and what each is.

use std::{path::PathBuf, process::Command, sync::Mutex};

use serde::{Deserialize, Serialize};

use crate::{Failure, kit::Kit, program::Program};

/// Exactly which app was opened, so that a result says nothing of another
/// version.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct App {
    pub id: String,
    pub version: String,
    pub commit: String,
    pub runtime: String,
    pub megabytes: u64,
}

impl App {
    /// Whether its ID is one that Flatpak would have.
    pub fn is_named(&self) -> bool {
        let letter = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        self.id.len() < 256 && self.id.contains('.') && self.id.chars().all(letter)
    }
}

/// Flathub's apps and runtimes, in a folder of their own. Flatpak changes an
/// installation for one program at a time.
#[derive(Debug)]
pub struct Apps {
    pub folder: PathBuf,
    flatpak: PathBuf,
    one: Mutex<()>,
}

impl Apps {
    pub fn at(folder: PathBuf, kit: &Kit) -> Result<Self, Failure> {
        std::fs::create_dir_all(&folder)?;
        let apps = Self {
            folder,
            flatpak: kit.path("stock/bin/flatpak"),
            one: Mutex::new(()),
        };
        let remote = kit.path("flathub.flatpakrepo");
        Program::output(
            apps.flatpak(&["remote-add", "--if-not-exists", "flathub"])
                .arg(remote),
        )?;
        Ok(apps)
    }

    fn flatpak(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.flatpak);
        command
            .env("FLATPAK_SYSTEM_DIR", &self.folder)
            .arg("--system")
            .args(args);
        command
    }

    pub fn install(&self, id: &str) -> Result<App, Failure> {
        let _one = self.one.lock().map_err(|_| "another app's thread failed")?;
        let mut install = self.flatpak(&["install", "-y", "--noninteractive", "flathub", id]);
        // Flathub's server refuses a download now and then.
        if Program::output(&mut install).is_err() {
            Program::output(&mut install)?;
        }
        let info = Program::text(self.flatpak(&["info", id]).env("LC_ALL", "C.UTF-8"))?;
        let field = |name: &str| {
            let mut lines = info.lines().map(str::trim);
            let value = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(": "));
            value.unwrap_or_default().to_owned()
        };
        Ok(App {
            id: id.to_owned(),
            version: field("Version"),
            commit: field("Commit"),
            runtime: field("Runtime"),
            megabytes: Self::megabytes(&field("Installed")),
        })
    }

    /// The runtimes stay, for the next app on them.
    pub fn remove(&self, id: &str) -> Result<(), Failure> {
        let _one = self.one.lock().map_err(|_| "another app's thread failed")?;
        Program::output(&mut self.flatpak(&["uninstall", "-y", "--noninteractive", id]))?;
        Ok(())
    }

    /// Of a size such as `1.2 GB`, which has a no-break space.
    fn megabytes(size: &str) -> u64 {
        let (number, unit) = size.split_once(char::is_whitespace).unwrap_or_default();
        let (whole, part) = number.split_once('.').unwrap_or((number, "0"));
        let whole: u64 = whole.parse().unwrap_or(0);
        match unit {
            "GB" => whole * 1000 + part.parse::<u64>().unwrap_or(0) * 100,
            "MB" => whole,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_has_no_text_in_it() {
        let named = |id: &str| {
            let id = id.to_owned();
            App {
                id,
                ..App::default()
            }
            .is_named()
        };
        assert!(named("com.github.wwmm.easyeffects") && named("org.a-b.C_1"));
        assert!(!named("") && !named("Paint") && !named("org.a.B\n## C") && !named("a.b](c)"));
    }

    #[test]
    fn sizes_are_flatpaks() {
        assert_eq!(Apps::megabytes("352.1\u{a0}MB"), 352);
        assert_eq!(Apps::megabytes("1.2 GB"), 1200);
        assert_eq!(Apps::megabytes("12 kB"), 0);
    }
}
