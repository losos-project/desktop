//! Whether the installed Flatpak may stand in for the image's copy.

use crate::{Keyring, Machine, Refusal, Remote};
use losos_plugin::Fs;
use losos_plugin::fs::Kind;

/// What the Flatpak is held against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    installation: String,
    remote: String,
    app: String,
    key: String,
    image: String,
}

impl Check {
    /// A check with each setting from `setting`, which knows them by name.
    ///
    /// # Errors
    /// `setting` does not know one of them.
    pub fn from_settings(setting: impl Fn(&str) -> Option<String>) -> Result<Self, Refusal> {
        let need = |name: &str| setting(name).ok_or_else(|| Refusal::Unset(name.to_owned()));
        Ok(Check {
            installation: need("installation")?,
            remote: need("remote")?,
            app: need("app")?,
            key: need("key")?,
            image: need("image")?,
        })
    }

    /// The folder with the Flatpak's files, once nothing speaks against it.
    ///
    /// # Errors
    /// The first thing that does.
    pub fn files(&self, machine: &impl Machine) -> Result<String, Refusal> {
        self.remote_is_ours(machine)?;
        let commit = self.commit(machine)?;
        let deployment = self.inside(&format!("{}/{commit}", self.app));
        let origin = format!("{}\0{commit}\0", self.remote);
        if !machine
            .read(&Fs::join(&deployment, "deploy"))?
            .starts_with(origin.as_bytes())
        {
            return Err(Refusal::OtherRemote(self.remote.clone()));
        }
        let files = Fs::join(&deployment, "files");
        self.only_root_changes(&self.inside("repo"), machine)?;
        self.only_root_changes(&files, machine)?;
        if Self::built(&files, machine)? < Self::built(&self.image, machine)? {
            return Err(Refusal::Older);
        }
        Ok(files)
    }

    fn inside(&self, path: &str) -> String {
        Fs::join(&self.installation, path)
    }

    /// Flatpak checked what it took from the remote with the key that it has
    /// for it, which must be the image's and no other.
    fn remote_is_ours(&self, machine: &impl Machine) -> Result<(), Refusal> {
        let config = machine.read(&self.inside("repo/config"))?;
        match Remote::in_config(&String::from_utf8_lossy(&config)).is_checked(&self.remote) {
            Some(true) => {}
            Some(false) => return Err(Refusal::Unsigned(self.remote.clone())),
            None => return Err(Refusal::NoRemote(self.remote.clone())),
        }
        let ours = machine.read(&self.key)?;
        let theirs =
            machine.read(&self.inside(&format!("repo/{}.trustedkeys.gpg", self.remote)))?;
        match Keyring::of(&ours).only_key() {
            Some(key) if Keyring::of(&theirs).only_key() == Some(key) => Ok(()),
            _ => Err(Refusal::OtherKey),
        }
    }

    /// What Flatpak last took from the remote for this app. Flatpak writes it
    /// only after it has checked the signature.
    fn commit(&self, machine: &impl Machine) -> Result<String, Refusal> {
        let path = self.inside(&format!("repo/refs/remotes/{}/{}", self.remote, self.app));
        let commit = String::from_utf8_lossy(&machine.read(&path)?)
            .trim_end()
            .to_owned();
        let digits = commit
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        if digits && commit.len() == 64 {
            Ok(commit)
        } else {
            Err(Refusal::NoCommit(path))
        }
    }

    /// Every directory from the installation down to `files` is root's, and
    /// neither a group nor everyone may write to it. What is in `files`
    /// Flatpak itself writes as root, and takes those rights away.
    fn only_root_changes(&self, files: &str, machine: &impl Machine) -> Result<(), Refusal> {
        let below = files.strip_prefix(&self.installation).unwrap_or(files);
        let mut path = self.installation.clone();
        let mut names = below.split('/').filter(|name| !name.is_empty());
        loop {
            let found = machine.look_at(&path)?;
            if found.kind != Kind::Dir {
                return Err(Refusal::NotADirectory(path));
            }
            if found.uid != 0 || found.mode & 0o022 != 0 {
                return Err(Refusal::Changeable(path));
            }
            let Some(name) = names.next() else {
                return Ok(());
            };
            path = Fs::join(&path, name);
        }
    }

    /// When the derisk in `files` was made, as its package says.
    fn built(files: &str, machine: &impl Machine) -> Result<u64, Refusal> {
        let text = machine.read(&Fs::join(files, "share/derisk/built"))?;
        String::from_utf8_lossy(&text)
            .trim()
            .parse()
            .map_err(|_| Refusal::Older)
    }
}
