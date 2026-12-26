//! Reading `manifest.json` into a [`Manifest`], the older and the newer
//! version alike.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::parts::{Permissions, Policies};
use super::{Accessible, Action, Background, Command, ContentScript, Error, Locale, Manifest};

#[must_use]
pub fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

impl Manifest {
    /// Reads `dir/manifest.json`, with its strings in `lang` (then the
    /// manifest's default locale) where it has `_locales`.
    ///
    /// # Errors
    /// When the file cannot be read, is not JSON, or describes no extension
    /// of manifest version 2 or 3 with a name.
    pub fn load(dir: &Path, lang: &str) -> Result<Self, Error> {
        let text = fs::read_to_string(dir.join("manifest.json"))?;
        // A UTF-8 byte order mark, which some packagers leave in.
        let raw: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        let default_locale = raw["default_locale"].as_str().map(str::to_owned);
        let locale = Locale::load(dir, lang, default_locale.as_deref());
        Self::parse(raw, &locale, default_locale)
    }

    pub(crate) fn parse(
        raw: Value,
        locale: &Locale,
        default_locale: Option<String>,
    ) -> Result<Self, Error> {
        let manifest_version = match raw["manifest_version"].as_u64() {
            Some(version @ (2 | 3)) => version,
            other => return Err(Error::Version(other.unwrap_or(0))),
        };
        let name = locale.text(&raw["name"]);
        if name.is_empty() {
            return Err(Error::NoName);
        }
        let permissions = Permissions::read(&raw, manifest_version);
        let optional_permissions = strings(&raw["optional_permissions"])
            .into_iter()
            .chain(strings(&raw["optional_host_permissions"]))
            .collect();
        let content_scripts = raw["content_scripts"].as_array().into_iter().flatten();
        let commands = raw["commands"].as_object().into_iter().flatten();
        let options_page = raw["options_ui"]["page"]
            .as_str()
            .or(raw["options_page"].as_str())
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        let policies = Policies::read(&raw["content_security_policy"]);
        Ok(Self {
            version: raw["version"].as_str().unwrap_or("0").to_owned(),
            default_locale,
            permissions: permissions.named,
            optional_permissions,
            host_permissions: permissions.hosts,
            content_scripts: content_scripts.map(ContentScript::read).collect(),
            background: Background::read(&raw["background"]),
            action: Action::read(&raw, &name, locale),
            options_page,
            accessible: Accessible::read(&raw["web_accessible_resources"], manifest_version),
            csp: policies.pages,
            sandbox_csp: policies.sandbox,
            sandbox_pages: strings(&raw["sandbox"]["pages"]),
            commands: commands
                .map(|(name, command)| Command::read(name, command, locale))
                .collect(),
            key: raw["key"].as_str().map(str::to_owned),
            name,
            raw,
        })
    }
}
