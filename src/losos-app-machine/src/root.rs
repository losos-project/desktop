//! What a machine sees as `/`.

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use crate::person::Person;

/// A folder of mount points and the few files a program expects, made for
/// one machine and thrown away with it.
pub struct Root<'a> {
    pub folder: PathBuf,
    pub person: &'a Person,
}

/// What of the host's a machine may find under the host's own path, for
/// the fonts, the icons and the time zone Flatpak hands an app.
#[derive(Clone, Copy)]
enum Shared {
    System,
    TimeZone,
}

impl Shared {
    const fn path(self) -> &'static str {
        match self {
            Self::System => "/run/current-system",
            Self::TimeZone => "/etc/localtime",
        }
    }
}

impl Root<'_> {
    pub fn build(&self) -> Result<()> {
        for folder in ["dev", "etc", "proc", "run", "sys", "tmp", "var/tmp"] {
            self.make_folder(Path::new(folder))?;
        }
        let Person { uid, gid, home, .. } = self.person;
        let home = home.display();
        self.write(
            "etc/passwd",
            &format!("root:x:0:0::/:/bin/sh\nuser:x:{uid}:{gid}::{home}:/bin/sh\n"),
        )?;
        self.write("etc/group", &format!("root:x:0:\nuser:x:{gid}:\n"))?;
        // crun's settings. By default a machine can have half a gigabyte of
        // the files mapped, which its kernel does not use, and by which it
        // could only confuse libkrun.
        self.write(".krun_vm.json", r#"{"virtiofs_shm_size": 0}"#)?;
        for shared in [Shared::System, Shared::TimeZone] {
            self.link(shared)?;
        }
        Ok(())
    }

    /// The machine sees the Nix store, so a link into it is all it takes.
    /// What is not there, on a computer that keeps its files elsewhere, is
    /// left out.
    fn link(&self, shared: Shared) -> Result<()> {
        let path = Path::new(shared.path());
        match path.canonicalize() {
            Ok(target) if target.starts_with("/nix/store") => {
                symlink(target, self.inside(path)).into_diagnostic()
            }
            _ => Ok(()),
        }
    }

    pub fn make_folder(&self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(self.inside(path))
            .into_diagnostic()
            .wrap_err_with(|| format!("making {} in the machine", path.display()))
    }

    fn write(&self, path: &str, text: &str) -> Result<()> {
        std::fs::write(self.folder.join(path), text)
            .into_diagnostic()
            .wrap_err_with(|| format!("writing {path} in the machine"))
    }

    fn inside(&self, path: &Path) -> PathBuf {
        self.folder.join(path.strip_prefix("/").unwrap_or(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_has_their_own_number_and_home() {
        let folder = tempfile::tempdir().unwrap();
        let person = Person {
            uid: 60001,
            gid: 60001,
            home: "/home/alice".into(),
            runtime: "/run/user/60001".into(),
        };
        let root = Root {
            folder: folder.path().into(),
            person: &person,
        };
        root.build().unwrap();
        let users = std::fs::read_to_string(folder.path().join("etc/passwd")).unwrap();
        assert!(users.contains("user:x:60001:60001::/home/alice:/bin/sh"));
        assert!(folder.path().join("var/tmp").is_dir());
    }
}
