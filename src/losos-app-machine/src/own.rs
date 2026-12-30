//! derisk's own apps, which come with the system as Flatpaks.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::names::AppId;
use crate::request::Request;
use crate::tool::{Tool, Tools};

/// One of them. The system installs them from its own remote, signed, and
/// nobody can replace them (docs/flatpak-remote.md). They manage the
/// computer, so they run by Flatpak's rules alone.
#[derive(Debug)]
pub struct Own<'a>(&'a Request);

impl<'a> Own<'a> {
    /// The app that `request` names, if it is one. The name alone says
    /// nothing: a person may install any app under it for themselves.
    pub fn of(tools: &Tools, request: &'a Request) -> Option<Self> {
        let app = &request.app;
        if !Self::folder(app)?.exists() {
            return None;
        }
        let asked = ["info", "--system", "--show-origin", app.as_str()];
        let origin = tools.output(Tool::Flatpak, &asked).ok()?;
        (origin.trim() == "losos").then_some(Self(request))
    }

    fn folder(app: &AppId) -> Option<PathBuf> {
        let derisk = app.as_str().starts_with("org.derisk.");
        derisk.then(|| Path::new("/var/lib/flatpak/app").join(app.as_str()))
    }

    /// `flatpak run`, of the system's copy.
    pub fn command(&self, tools: &Tools) -> Command {
        let mut command = tools.command(Tool::Flatpak);
        command.args(["run", "--system"]).args(self.0.for_flatpak());
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_derisks_apps_are_looked_up() {
        let folder = |app| Own::folder(&AppId::parse(app).unwrap());
        assert!(folder("org.derisk.settings").is_some());
        assert!(folder("org.gimp.GIMP").is_none());
        assert!(folder("org.deriskier.settings").is_none());
    }
}
