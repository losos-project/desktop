//! Where Flathub's apps are installed.

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

use crate::{Failure, app::App, kit::Kit, program::Program};

/// Flathub's apps and runtimes, in a folder of their own. Flatpak changes an
/// installation for one program at a time.
#[derive(Debug)]
pub struct Apps {
    folder: PathBuf,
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

    pub fn folder(&self) -> &Path {
        &self.folder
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
        let install = |name: &str| {
            Program::output(&mut self.flatpak(&[
                "install",
                "-y",
                "--noninteractive",
                "flathub",
                name,
            ]))
        };
        // Flathub's server refuses a download now and then, and an app that is
        // there in several branches, as Wine is, needs its whole name.
        if install(id).is_err() {
            install(&self.newest(id)?)?;
        }
        let info = Program::text(self.flatpak(&["info", id]).env("LC_ALL", "C.UTF-8"))?;
        let field = |name: &str| {
            let mut lines = info.lines().map(str::trim);
            let value = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(": "));
            value.unwrap_or_default().to_owned()
        };
        Ok(App::of_flathub(
            id,
            &field("Version"),
            &field("Commit"),
            &field("Runtime"),
            Self::megabytes(&field("Installed Size")),
        ))
    }

    /// The app with its newest branch.
    fn newest(&self, id: &str) -> Result<String, Failure> {
        let columns = "--columns=application,branch";
        let all = Program::text(&mut self.flatpak(&["remote-ls", "--app", columns, "flathub"]))?;
        Self::newest_of(&all, id).ok_or_else(|| format!("Flathub has no {id}").into())
    }

    /// Branches are named by a date, as `stable-26.08`, or just `stable`.
    fn newest_of(all: &str, id: &str) -> Option<String> {
        let lines = all.lines().map(str::split_whitespace);
        let branches = lines.filter_map(|mut line| (line.next()? == id).then(|| line.next())?);
        Some(format!("app/{id}//{}", branches.max()?))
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
mod tests;
