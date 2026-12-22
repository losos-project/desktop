//! Where installed extensions live and how one gets there. Each is unpacked
//! under `~/.local/share/danube/extensions/<id>/`, the id being the one
//! Chrome would give it ([`Manifest::id`]), so the same extension installed
//! twice replaces itself, when its signature shows that it is the same
//! ([`Replace`]). `~/.config/danube/extensions` lists one
//! `<id> enabled|disabled` per line; an extension absent from it is enabled,
//! so a fresh install needs no line.
//!
//! An install takes a `.zip`, a Chrome `.crx` (a zip after its header), a
//! Firefox `.xpi` (a zip under another name) or an unpacked directory. The
//! zip crate reads the archive, built with deflate and nothing else: the
//! extension stores write entries stored or deflated, and a reader of our
//! own was more code to keep right than the crate is to depend on.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::crx::{self, Signed};
use super::manifest::{self, Manifest};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{path}: {source}")]
    Manifest {
        path: PathBuf,
        source: manifest::Error,
    },
    #[error("{0} is not a zip, crx, xpi or directory")]
    Format(PathBuf),
    #[error("the archive is malformed: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("the archive holds a path it may not: {0}")]
    Path(String),
    #[error("{0}: no such extension")]
    Unknown(String),
    #[error("{path} was refused: {source}")]
    Crx { path: PathBuf, source: crx::Error },
    #[error(
        "{name} ({id}) is installed already, and nothing shows this package is by the same author; \
         install it with --replace if you made it or trust it"
    )]
    Unproven { name: String, id: String },
}

/// What an install may take the place of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replace {
    /// An earlier version signed with the same key, and nothing else.
    Proven,
    /// Whatever has the package's id: the person said so.
    Anything,
}

/// One installed extension: where it is and whether the person turned it
/// off.
#[derive(Debug)]
pub struct Installed {
    pub id: String,
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub enabled: bool,
}

/// The two paths above, kept together so the runtime and the `install-extension`
/// command agree on them.
#[derive(Clone, Debug)]
pub struct Store {
    pub root: PathBuf,
    pub state: PathBuf,
}

impl Store {
    pub fn new(home: &Path) -> Self {
        Self {
            root: home.join(".local/share/danube/extensions"),
            state: home.join(".config/danube/extensions"),
        }
    }

    /// Every installed extension whose manifest still parses, in id order.
    /// `lang` picks the `_locales` messages its strings are shown in.
    pub fn list(&self, lang: &str) -> Vec<Installed> {
        let state = self.read_state();
        let Ok(entries) = fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            match Manifest::load(&dir, lang) {
                Ok(manifest) => found.push(Installed {
                    enabled: state.get(&id).copied().unwrap_or(true),
                    id,
                    dir,
                    manifest,
                }),
                // A half-written or foreign directory stays out of the way
                // rather than breaking every other extension.
                Err(error) => tracing::warn!("{}: {error}", dir.display()),
            }
        }
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// Installs `source`, replacing an earlier copy of the same extension
    /// when its signature proves it is one or `replace` allows it anyway,
    /// and returns what landed.
    pub fn install(&self, source: &Path, replace: Replace, lang: &str) -> Result<Installed, Error> {
        fs::create_dir_all(&self.root)?;
        // Unpack beside the final place so the rename at the end stays on
        // one filesystem, and so a failed install leaves nothing under an id.
        let staging = self.root.join(format!(".installing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging)?;
        let result = self.stage(source, &staging, replace, lang);
        let (id, manifest) = match result {
            Ok(found) => found,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };
        let dir = self.root.join(&id);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        fs::rename(&staging, &dir)?;
        let enabled = self.read_state().get(&id).copied().unwrap_or(true);
        Ok(Installed {
            id,
            dir,
            manifest,
            enabled,
        })
    }

    fn stage(
        &self,
        source: &Path,
        staging: &Path,
        replace: Replace,
        lang: &str,
    ) -> Result<(String, Manifest), Error> {
        let mut key = None;
        if source.is_dir() {
            copy_tree(source, staging)?;
        } else {
            let bytes = fs::read(source)?;
            if Signed::is_crx(&bytes) {
                let signed = Signed::verify(&bytes).map_err(|error| Error::Crx {
                    path: source.to_path_buf(),
                    source: error,
                })?;
                extract(signed.zip, staging)?;
                key = Some(signed.key.to_vec());
            } else if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
                extract(&bytes, staging)?;
            } else {
                return Err(Error::Format(source.to_path_buf()));
            }
        }
        // A zip made of a folder (`ext/manifest.json`) unpacks one level
        // down; hoist that level when it is the only thing there.
        hoist_single_directory(staging)?;
        if let Some(key) = &key {
            keep_key(staging, key)?;
        }
        let manifest = Manifest::load(staging, lang).map_err(|source| Error::Manifest {
            path: staging.join("manifest.json"),
            source,
        })?;
        let id = manifest.id();
        // A package nobody signed names its id itself, in its manifest. It
        // does not get to take over an extension and what it has stored.
        if key.is_none() && replace == Replace::Proven && self.root.join(&id).exists() {
            let name = manifest.name;
            return Err(Error::Unproven { name, id });
        }
        Ok((id, manifest))
    }

    /// Removes an extension's files and its state line.
    pub fn uninstall(&self, id: &str) -> Result<(), Error> {
        let dir = self.root.join(id);
        if !dir.is_dir() {
            return Err(Error::Unknown(id.to_string()));
        }
        fs::remove_dir_all(&dir)?;
        let mut state = self.read_state();
        state.remove(id);
        self.write_state(&state)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<(), Error> {
        let mut state = self.read_state();
        if enabled {
            // Enabled is the default, so the line goes rather than stays.
            state.remove(id);
        } else {
            state.insert(id.to_string(), false);
        }
        self.write_state(&state)
    }

    fn read_state(&self) -> BTreeMap<String, bool> {
        let mut state = BTreeMap::new();
        if let Ok(text) = fs::read_to_string(&self.state) {
            for line in text.lines() {
                let mut words = line.split_whitespace();
                if let (Some(id), Some(word)) = (words.next(), words.next()) {
                    state.insert(id.to_string(), word != "disabled");
                }
            }
        }
        state
    }

    fn write_state(&self, state: &BTreeMap<String, bool>) -> Result<(), Error> {
        if let Some(parent) = self.state.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut text = String::new();
        for (id, enabled) in state {
            text.push_str(id);
            text.push(' ');
            text.push_str(if *enabled { "enabled" } else { "disabled" });
            text.push('\n');
        }
        // Written whole then renamed, so a crash leaves the old list, never
        // half of the new one.
        let temp = self.state.with_extension("tmp");
        fs::File::create(&temp)?.write_all(text.as_bytes())?;
        fs::rename(&temp, &self.state)?;
        Ok(())
    }
}

/// Writes the key a CRX proved into its unpacked manifest, as Chrome does,
/// over any the manifest claims: the id, which the extension's own pages and
/// its servers rely on, comes from it.
fn keep_key(dir: &Path, key: &[u8]) -> Result<(), Error> {
    use base64::Engine as _;
    let path = dir.join("manifest.json");
    let Ok(text) = fs::read_to_string(&path) else { return Ok(()) };
    let Ok(Value::Object(mut raw)) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
        return Ok(());
    };
    raw.insert("key".into(), base64::engine::general_purpose::STANDARD.encode(key).into());
    fs::write(&path, serde_json::to_vec_pretty(&raw).unwrap_or_default())?;
    Ok(())
}

/// Unpacks `zip` into `into`, refusing entries that would land outside it.
/// The zip crate's own `enclosed_name` would refuse them too, but
/// [`safe_relative`] is what inline.rs and the runtime check names with, so
/// one rule decides for all three.
fn extract(zip: &[u8], into: &Path) -> Result<(), Error> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let target = into.join(safe_relative(&entry.name()?)?);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut fs::File::create(&target)?)?;
    }
    Ok(())
}

/// `name` as a path with no `..`, no root and no drive, or the error that
/// says why it was refused: an archive from the web does not get to write
/// outside its directory.
pub(super) fn safe_relative(name: &str) -> Result<PathBuf, Error> {
    let path = Path::new(name);
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => relative.push(part),
            Component::CurDir => {}
            _ => return Err(Error::Path(name.to_string())),
        }
    }
    if relative.as_os_str().is_empty() {
        return Err(Error::Path(name.to_string()));
    }
    Ok(relative)
}

/// The real path of `name` inside `dir`, when it is a file that stays there:
/// no `..`, root or drive in `name`, and no link in it that leads out. An
/// extension reaches its own files and no others.
pub(super) fn contained(dir: &Path, name: &str) -> Option<PathBuf> {
    let relative = safe_relative(name.trim_start_matches('/')).ok()?;
    let root = dir.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    path.starts_with(&root).then_some(path)
}

/// When `dir` holds one directory and nothing else, its contents move up
/// and it goes.
fn hoist_single_directory(dir: &Path) -> Result<(), Error> {
    if dir.join("manifest.json").exists() {
        return Ok(());
    }
    let entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    let [only] = entries.as_slice() else {
        return Ok(());
    };
    let inner = only.path();
    if !inner.is_dir() || !inner.join("manifest.json").exists() {
        return Ok(());
    }
    // Moved aside first: a child named like its parent would otherwise
    // collide on the way up.
    let aside = dir.join(".hoisting");
    fs::rename(&inner, &aside)?;
    for entry in fs::read_dir(&aside)? {
        let entry = entry?;
        fs::rename(entry.path(), dir.join(entry.file_name()))?;
    }
    fs::remove_dir(&aside)?;
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        }
        // Symlinks are left behind: one pointing outside the extension
        // would otherwise serve that file at chrome-extension://.
    }
    Ok(())
}

#[cfg(test)]
mod tests;
