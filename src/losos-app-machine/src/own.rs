//! derisk's own apps, which come with the system as Flatpaks.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::drawing::Drawing;
use crate::names::AppId;
use crate::overrides::Overrides;
use crate::permissions::Permissions;
use crate::person::Person;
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
        command.args(["run", "--system"]);
        if self.on_the_processor() {
            command.arg("--allow=jit");
        }
        command.args(self.0.for_flatpak());
        command
    }

    /// Whether it draws without a graphics card, for want of one or because
    /// Settings says so. Mesa makes machine code for that (docs/jit.md), and
    /// derisk's apps draw with nothing slower.
    fn on_the_processor(&self) -> bool {
        let told = std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_some();
        let kept_off = |person: Person| {
            let changes = Overrides::of(&person).about(&self.0.app);
            !Permissions::new("", changes).graphics()
        };
        told || !Drawing::has_card() || Person::from_environment().is_ok_and(kept_off)
    }
}

#[cfg(test)]
mod tests;
