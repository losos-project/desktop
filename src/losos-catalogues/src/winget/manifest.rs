//! A version's manifest: its texts and its installers.

use serde::Deserialize;

use crate::{app::App, digest::Digest, error::Error, lead::Part, words::Words};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Manifest {
    package_name: String,
    package_version: String,
    publisher: String,
    license: String,
    package_url: String,
    publisher_url: String,
    short_description: String,
    description: String,
    icons: Vec<Icon>,
    /// What an installer below that does not say has.
    installer_type: String,
    installers: Vec<Installer>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Icon {
    #[serde(rename = "IconUrl")]
    url: String,
    #[serde(rename = "IconFileType")]
    kind: String,
    #[serde(rename = "IconSha256")]
    sha256: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Installer {
    #[serde(rename = "Architecture")]
    architecture: String,
    #[serde(rename = "InstallerUrl")]
    url: String,
    #[serde(rename = "InstallerSha256")]
    sha256: String,
    #[serde(rename = "InstallerType")]
    kind: String,
}

impl Manifest {
    pub fn read(yaml: &[u8]) -> Result<Self, Error> {
        serde_saphyr::from_slice(yaml).map_err(|e| Error::Unexpected("winget", e.to_string()))
    }

    pub fn app(self, id: &str) -> App {
        App {
            id: id.to_owned(),
            name: self.package_name,
            summary: Words(&self.short_description).line(),
            description: Words(if self.description.is_empty() {
                &self.short_description
            } else {
                &self.description
            })
            .plain(),
            developer: self.publisher,
            license: self.license,
            homepage: if self.package_url.is_empty() {
                self.publisher_url
            } else {
                self.package_url
            },
            version: self.package_version,
            icon: !self.icons.is_empty(),
            checked: true,
            ..App::default()
        }
    }

    /// The installer the virtual PC gets: for its own processor before one
    /// that Windows emulates, and one that installs before a loose program
    /// or an archive.
    pub fn part(&self, id: &str) -> Result<Part, Error> {
        let best = self
            .installers
            .iter()
            .filter_map(|installer| Some((self.rank(installer)?, installer)))
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, installer)| installer)
            .ok_or_else(|| Error::NoVersion(id.to_owned()))?;
        let sha256 = Digest::hex(&best.sha256)
            .ok_or_else(|| Error::Unexpected("winget", "an installer without a digest".into()))?;
        Ok(Part {
            url: best.url.clone(),
            sha256: Some(sha256),
            size: None,
            signer: None,
        })
    }

    fn rank(&self, installer: &Installer) -> Option<(u8, u8)> {
        let architecture = match installer.architecture.as_str() {
            "x64" => 0,
            "neutral" => 1,
            "x86" => 2,
            _ => return None,
        };
        let kind = if installer.kind.is_empty() {
            &self.installer_type
        } else {
            &installer.kind
        };
        let kind = match kind.as_str() {
            "portable" => 1,
            "zip" => 2,
            // Microsoft's own store installs it, and there is no file.
            "msstore" => return None,
            _ => 0,
        };
        Some((architecture, kind))
    }

    pub fn icon(&self) -> Option<(String, String)> {
        self.icons
            .iter()
            .find(|icon| matches!(icon.kind.as_str(), "png" | "ico" | "jpeg"))
            .map(|icon| (icon.url.clone(), icon.sha256.clone()))
    }
}
