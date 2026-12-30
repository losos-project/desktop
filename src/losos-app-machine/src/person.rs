//! The person whose app it is.

use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use miette::{Context, IntoDiagnostic, Result};

use crate::tool::Reason;

/// Who runs the app, and where their things are. The app's machine has the
/// same user ID and the same paths, since the paths and the user ID that
/// cross the bus have to mean the same on both sides.
#[derive(Clone, Debug)]
pub struct Person {
    pub uid: u32,
    pub gid: u32,
    pub home: PathBuf,
    pub runtime: PathBuf,
}

impl Person {
    pub fn from_environment() -> Result<Self> {
        let folder = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .into_diagnostic_or(&format!("{name} is not set"))
        };
        let runtime = folder("XDG_RUNTIME_DIR")?;
        let meta = std::fs::metadata(&runtime)
            .into_diagnostic()
            .wrap_err_with(|| format!("reading {}", runtime.display()))?;
        Ok(Self {
            uid: meta.uid(),
            gid: meta.gid(),
            home: folder("HOME")?,
            runtime,
        })
    }

    /// Where `app` keeps its data: the one folder of theirs it sees.
    pub fn data(&self, app: &crate::names::AppId) -> PathBuf {
        self.home.join(".var/app").join(app.as_str())
    }

    /// What `app` finds as their home folder. It is apart from the app's
    /// data, which the app can change: a link left in this folder's place
    /// would have the next machine open what it leads to.
    pub fn home_for(&self, app: &crate::names::AppId) -> PathBuf {
        let homes = self.home.join(".local/share/losos-app-machine");
        homes.join(app.as_str())
    }

    /// The sound server for apps' machines (nixos/modules/flatpak-apps.nix).
    /// Not `pulse/native`, their own: it loads modules for its clients, which
    /// write files and open ports here. Where this is missing, an app is
    /// silent.
    pub fn sound(&self) -> PathBuf {
        self.runtime.join("losos-app-machine/sound")
    }

    /// The same, as programs are told of it.
    pub fn sound_address(&self) -> String {
        format!("unix:{}", self.sound().display())
    }

    /// Where the desktop says that `app`, which it opened before anyone
    /// asked for it, is shown now.
    pub fn waiting(&self, app: &crate::names::AppId) -> PathBuf {
        let waiting = self.runtime.join("losos-app-machine/waiting");
        waiting.join(app.as_str())
    }

    /// Their own Flatpak installation.
    pub fn installation(&self) -> PathBuf {
        self.home.join(".local/share/flatpak")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_never_gets_the_persons_own_sound_server() {
        let person = Person {
            uid: 1000,
            gid: 1000,
            home: "/home/alice".into(),
            runtime: "/run/user/1000".into(),
        };
        let sound = person.sound();
        assert_eq!(
            sound.to_str(),
            Some("/run/user/1000/losos-app-machine/sound")
        );
        assert!(!sound.starts_with(person.runtime.join("pulse")));
    }
}
