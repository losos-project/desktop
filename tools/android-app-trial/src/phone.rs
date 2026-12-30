//! The virtual Pixel, through `adb` and LosOS's own programs.

use std::{
    collections::HashSet,
    process::{Child, Command, Stdio},
};

use crate::{Failure, log::Log, program::Program};

pub struct Phone {
    serial: String,
}

/// How an install went.
#[derive(Debug, Eq, PartialEq)]
pub enum Install {
    /// The app is on the phone, under this package.
    Done(String),
    /// Android refused it, and why.
    Refused(String),
    /// There is nothing to open: it was not downloaded, or has no icon.
    NotGot(String),
}

impl Phone {
    /// The Pixel, which has to be running.
    pub fn running() -> Result<Self, Failure> {
        let status = Program::output(Command::new("android-app-support").arg("status"))?;
        let status: serde_json::Value = serde_json::from_slice(&status)?;
        match (status["state"].as_str(), status["serial"].as_str()) {
            (Some("running"), Some(serial)) => Ok(Self {
                serial: serial.to_owned(),
            }),
            _ => Err(format!("the Pixel is not running: {status}").into()),
        }
    }

    pub fn shell(&self, args: &[&str]) -> Result<String, Failure> {
        let mut adb = Command::new("adb");
        Program::text(adb.args(["-s", &self.serial, "shell"]).args(args))
            .map(|out| out.replace('\r', ""))
    }

    /// The packages people installed, `package:` before each.
    pub fn packages(&self) -> Result<HashSet<String>, Failure> {
        let list = self.shell(&["pm", "list", "packages", "-3"])?;
        let names = list
            .lines()
            .filter_map(|line| line.strip_prefix("package:"));
        Ok(names.map(str::to_owned).collect())
    }

    /// Starts it again after it stopped, with none but `own` left on it.
    pub fn start_again(&self, own: &HashSet<String>) -> Result<(), Failure> {
        // A start does nothing to one that still runs but no longer answers.
        for command in ["stop", "start"] {
            Program::output(Command::new("android-app-support").arg(command))?;
        }
        for package in self.packages()?.difference(own) {
            self.remove(package)?;
        }
        Ok(())
    }

    /// Installs `SOURCE/ID` as the Store does.
    pub fn install(&self, app: &str) -> Result<Install, Failure> {
        let (source, id) = app.split_once('/').ok_or("an app is SOURCE/ID")?;
        let before = self.packages()?;
        let out = Command::new("losos-catalogues")
            .args(["install", source, id])
            .output()?;
        let said = String::from_utf8_lossy(&out.stderr);
        let why = said.trim().lines().last().unwrap_or_default();
        if !out.status.success() {
            return Ok(Install::failed(why));
        }
        let new = self.packages()?.difference(&before).next().cloned();
        let Some(package) = new else {
            return Ok(Install::NotGot("nothing new is on the phone".to_owned()));
        };
        if self.has_icon(&package)? {
            return Ok(Install::Done(package));
        }
        self.remove(&package)?;
        let why = "it has no icon to open it with, as an add-on hasn't";
        Ok(Install::NotGot(why.to_owned()))
    }

    /// Whether the phone's home screen would show `package`.
    fn has_icon(&self, package: &str) -> Result<bool, Failure> {
        let launcher = "android.intent.category.LAUNCHER";
        let ask = [
            "cmd",
            "package",
            "resolve-activity",
            "--brief",
            "-c",
            launcher,
            package,
        ];
        let activity = self.shell(&ask)?;
        Ok(activity
            .lines()
            .last()
            .is_some_and(|line| line.contains('/')))
    }

    /// The version of `package` that is installed, as its maker writes it.
    pub fn version(&self, package: &str) -> Result<String, Failure> {
        let dump = self.shell(&["dumpsys", "package", package])?;
        let mut lines = dump.lines().map(str::trim);
        let version = lines.find_map(|line| line.strip_prefix("versionName="));
        Ok(version.unwrap_or_default().to_owned())
    }

    /// Opens `package` in a window of its own, as its icon does.
    pub fn open(package: &str) -> Result<Child, Failure> {
        let mut run = Command::new("android-app-support");
        run.args(["run", package])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(run.spawn()?)
    }

    pub fn is_alive(&self, package: &str) -> bool {
        // pidof fails when there is no such process.
        self.shell(&["pidof", package])
            .is_ok_and(|pids| !pids.is_empty())
    }

    pub fn forget_log(&self) -> Result<(), Failure> {
        self.shell(&["logcat", "-c"]).map(drop)
    }

    /// What the log says about why `package` ended or shows nothing.
    pub fn said(&self, package: &str) -> Vec<String> {
        let log = self.shell(&["logcat", "-d", "-v", "brief"]);
        let mut said = Log::new(log.unwrap_or_default()).about(package);
        if self.hides(package) {
            said.push("Its window is marked secure, so Android draws it black here.".to_owned());
        }
        said
    }

    /// Whether the app forbids pictures of its window. Such a window is
    /// black on a display that isn't the phone's own.
    pub fn hides(&self, package: &str) -> bool {
        Self::is_secure(&self.windows(), package)
    }

    /// Whether Android says in a window of its own that the app stopped,
    /// which looks like a window of the app's from outside.
    pub fn has_stopped(&self, package: &str) -> bool {
        Self::tells_a_stop(&self.windows(), package)
    }

    fn windows(&self) -> String {
        let windows = self.shell(&["dumpsys", "window", "windows"]);
        windows.unwrap_or_default()
    }

    fn is_secure(windows: &str, package: &str) -> bool {
        windows.split("Window #").any(|window| {
            let mut words = window.split([' ', '=', '\n', '\r']);
            window.contains(package) && words.any(|word| word == "SECURE")
        })
    }

    fn tells_a_stop(windows: &str, package: &str) -> bool {
        ["Application Error: ", "Application Not Responding: "]
            .iter()
            .any(|title| windows.contains(&format!("{title}{package}")))
    }

    /// Leaves the phone as it was before `package` came.
    pub fn remove(&self, package: &str) -> Result<(), Failure> {
        self.shell(&["am", "force-stop", package])?;
        self.shell(&["pm", "uninstall", package]).map(drop)
    }
}

impl Install {
    /// losos-catalogues' own words: what Android refused starts like this.
    fn failed(why: &str) -> Self {
        match why.strip_prefix("Android did not take it: ") {
            Some(why) => Self::Refused(why.to_owned()),
            None => Self::NotGot(why.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests;
