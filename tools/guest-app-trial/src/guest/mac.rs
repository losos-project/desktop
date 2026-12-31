//! macOS, with the casks of Homebrew.

use std::process::Command;

use app_trial::Failure;

use super::{Guest, Own, run::Run};

pub struct Mac;

impl Mac {
    fn brew(args: &[&str], cask: &str, minutes: u64) -> Result<String, Failure> {
        let mut command = Command::new("brew");
        command
            .env("HOMEBREW_NO_AUTO_UPDATE", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
            .env("HOMEBREW_NO_ENV_HINTS", "1")
            .args(args)
            .arg(cask);
        Run::within(&mut command, minutes)
    }
}

impl Guest for Mac {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn known(&self) -> &'static str {
        "TextEdit"
    }

    fn install(&self, package: &str) -> Result<String, Failure> {
        // In place of the app that a runner has already.
        Self::brew(&["install", "--cask", "--force"], package, 10)?;
        // macOS asks before the first start of a downloaded app, and nobody is
        // here to click "Open". Homebrew has checked the download's hash.
        // Only what has the mark: to go through a runner's copies of Xcode
        // takes many minutes.
        let mut trust = Command::new("/usr/bin/find");
        trust.args(["/Applications", "-maxdepth", "2", "-xattrname"]);
        trust.args(["com.apple.quarantine", "-exec", "/usr/bin/xattr", "-dr"]);
        trust.args(["com.apple.quarantine", "{}", "+"]);
        let _ = Run::within(&mut trust, 5);
        let listed = Self::brew(&["list", "--cask", "--versions"], package, 2)?;
        let version = listed.split_whitespace().nth(1);
        Ok(version.unwrap_or("unknown").to_owned())
    }

    fn open(&self, id: &str, _name: &str) -> Result<(), Failure> {
        Run::within(Command::new("/usr/bin/open").args(["-b", id]), 2).map(drop)
    }

    fn windows(&self) -> Result<Vec<Own>, Failure> {
        let mut command = Command::new("/usr/bin/osascript");
        command.args(["-l", "JavaScript", "-e", include_str!("mac-windows.js")]);
        let listed = Run::within(&mut command, 1)?;
        Ok(listed.lines().filter_map(Own::read).collect())
    }

    fn end(&self, window: &Own) {
        let process = window.process().to_string();
        let _ = Run::within(Command::new("/bin/kill").args(["-9", &process]), 1);
    }

    fn is_systems(&self, app: &str) -> bool {
        app.starts_with("com.apple.")
    }
}
