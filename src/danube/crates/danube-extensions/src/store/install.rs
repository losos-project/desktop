//! Installing a package: staged beside the final place, read, checked
//! against what is installed already, and renamed under its id.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::super::crx::Signed;
use super::super::manifest::Manifest;
use super::unpack::{copy_tree, extract, hoist_single_directory};
use super::{Error, Installed, Replace, Store};

impl Store {
    /// Installs `source`, replacing an earlier copy of the same extension
    /// when its signature proves it is one or `replace` allows it anyway,
    /// and returns what landed.
    ///
    /// # Errors
    /// When `source` is no extension, may not replace the one installed, or
    /// cannot be unpacked or moved into place.
    pub fn install(&self, source: &Path, replace: Replace, lang: &str) -> Result<Installed, Error> {
        fs::create_dir_all(&self.root)?;
        // Unpack beside the final place so the rename at the end stays on
        // one filesystem, and so a failed install leaves nothing under an id.
        let staging = self
            .root
            .join(format!(".installing-{}", std::process::id()));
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
}

/// Writes the key a CRX proved into its unpacked manifest, as Chrome does,
/// over any the manifest claims: the id, which the extension's own pages and
/// its servers rely on, comes from it.
fn keep_key(dir: &Path, key: &[u8]) -> Result<(), Error> {
    use base64::Engine as _;
    let path = dir.join("manifest.json");
    let Ok(text) = fs::read_to_string(&path) else {
        return Ok(());
    };
    let Ok(Value::Object(mut raw)) =
        serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
    else {
        return Ok(());
    };
    raw.insert(
        "key".into(),
        base64::engine::general_purpose::STANDARD.encode(key).into(),
    );
    fs::write(&path, serde_json::to_vec_pretty(&raw).unwrap_or_default())?;
    Ok(())
}
