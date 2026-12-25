//! Reading `manifest.json` into a [`Manifest`], the older and the newer
//! version alike.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::{
    is_pattern, Accessible, Action, Background, Command, ContentScript, Error, Locale, Manifest,
};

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
            Some(2) => 2,
            Some(3) => 3,
            other => return Err(Error::Version(other.unwrap_or(0))),
        };
        let text = |v: &Value| locale.substitute(v.as_str().unwrap_or_default());
        let name = text(&raw["name"]);
        if name.is_empty() {
            return Err(Error::NoName);
        }
        let mut permissions = strings(&raw["permissions"]);
        let mut host_permissions = strings(&raw["host_permissions"]);
        if manifest_version == 2 {
            // Manifest V2 lists hosts among the permissions.
            let (hosts, named): (Vec<String>, Vec<String>) =
                permissions.into_iter().partition(|p| is_pattern(p));
            permissions = named;
            host_permissions.extend(hosts);
        }
        let optional_permissions = strings(&raw["optional_permissions"])
            .into_iter()
            .chain(strings(&raw["optional_host_permissions"]))
            .collect();
        let content_scripts = raw["content_scripts"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|cs| ContentScript {
                        matches: strings(&cs["matches"]),
                        exclude_matches: strings(&cs["exclude_matches"]),
                        js: strings(&cs["js"]),
                        css: strings(&cs["css"]),
                        at_start: cs["run_at"].as_str() == Some("document_start"),
                        all_frames: cs["all_frames"].as_bool().unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let bg = &raw["background"];
        let background = if let Some(worker) = bg["service_worker"].as_str() {
            Some(Background::ServiceWorker {
                path: worker.to_owned(),
                module: bg["type"].as_str() == Some("module"),
            })
        } else if let Some(page) = bg["page"].as_str() {
            Some(Background::Page(page.to_owned()))
        } else if bg["scripts"].is_array() {
            Some(Background::Scripts(strings(&bg["scripts"])))
        } else {
            None
        };
        let action = [&raw["action"], &raw["browser_action"], &raw["page_action"]]
            .into_iter()
            .find(|a| a.is_object())
            .map(|a| Action {
                title: match text(&a["default_title"]) {
                    t if t.is_empty() => name.clone(),
                    t => t,
                },
                popup: a["default_popup"]
                    .as_str()
                    .filter(|p| !p.is_empty())
                    .map(str::to_owned),
            });
        let options_page = raw["options_ui"]["page"]
            .as_str()
            .or(raw["options_page"].as_str())
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        let accessible = match &raw["web_accessible_resources"] {
            Value::Array(entries) if manifest_version == 3 => entries
                .iter()
                .map(|e| Accessible {
                    resources: strings(&e["resources"]),
                    matches: strings(&e["matches"]),
                })
                .collect(),
            // Manifest V2 lets every page load them.
            Value::Array(_) => vec![Accessible {
                resources: strings(&raw["web_accessible_resources"]),
                matches: vec!["<all_urls>".into()],
            }],
            _ => Vec::new(),
        };
        // Chrome's defaults, which also forbid remote code; the manifest's
        // own policy wins when it has one.
        let default_csp = "script-src 'self'; object-src 'self'";
        let (csp, sandbox_csp) = match &raw["content_security_policy"] {
            Value::String(s) => (s.clone(), String::new()),
            Value::Object(o) => (
                o.get("extension_pages")
                    .and_then(Value::as_str)
                    .unwrap_or(default_csp)
                    .to_owned(),
                o.get("sandbox")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ),
            _ => (default_csp.to_owned(), String::new()),
        };
        let sandbox_csp = if sandbox_csp.is_empty() {
            "sandbox allow-scripts allow-forms allow-popups allow-modals; script-src 'self' 'unsafe-inline' 'unsafe-eval'; child-src 'self';".to_owned()
        } else {
            sandbox_csp
        };
        let sandbox_pages = strings(&raw["sandbox"]["pages"]);
        let commands = raw["commands"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(name, c)| Command {
                        name: name.clone(),
                        key: c["suggested_key"]["linux"]
                            .as_str()
                            .or(c["suggested_key"]["default"].as_str())
                            .map(str::to_owned),
                        description: text(&c["description"]),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            name,
            version: raw["version"].as_str().unwrap_or("0").to_owned(),
            default_locale,
            permissions,
            optional_permissions,
            host_permissions,
            content_scripts,
            background,
            action,
            options_page,
            accessible,
            csp,
            sandbox_csp,
            sandbox_pages,
            commands,
            key: raw["key"].as_str().map(str::to_owned),
            raw,
        })
    }
}
