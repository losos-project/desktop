//! Reading each part of a manifest that the runtime acts on.

use serde_json::Value;

use super::{is_pattern, strings, Accessible, Action, Background, Command, ContentScript, Locale};

impl ContentScript {
    /// One entry of `content_scripts`.
    pub(super) fn read(entry: &Value) -> Self {
        Self {
            matches: strings(&entry["matches"]),
            exclude_matches: strings(&entry["exclude_matches"]),
            js: strings(&entry["js"]),
            css: strings(&entry["css"]),
            at_start: entry["run_at"].as_str() == Some("document_start"),
            all_frames: entry["all_frames"].as_bool().unwrap_or(false),
        }
    }
}

impl Background {
    pub(super) fn read(background: &Value) -> Option<Self> {
        if let Some(worker) = background["service_worker"].as_str() {
            return Some(Self::ServiceWorker {
                path: worker.to_owned(),
                module: background["type"].as_str() == Some("module"),
            });
        }
        if let Some(page) = background["page"].as_str() {
            return Some(Self::Page(page.to_owned()));
        }
        let scripts = &background["scripts"];
        scripts.is_array().then(|| Self::Scripts(strings(scripts)))
    }
}

impl Action {
    /// The toolbar button, titled as the extension is when it names no
    /// title of its own.
    pub(super) fn read(raw: &Value, name: &str, locale: &Locale) -> Option<Self> {
        let action = [&raw["action"], &raw["browser_action"], &raw["page_action"]]
            .into_iter()
            .find(|action| action.is_object())?;
        let title = locale.text(&action["default_title"]);
        Some(Self {
            title: if title.is_empty() {
                name.to_owned()
            } else {
                title
            },
            popup: filled(&action["default_popup"]),
        })
    }
}

impl Accessible {
    pub(super) fn read(resources: &Value, manifest_version: u64) -> Vec<Self> {
        match resources {
            Value::Array(entries) if manifest_version == 3 => entries
                .iter()
                .map(|entry| Self {
                    resources: strings(&entry["resources"]),
                    matches: strings(&entry["matches"]),
                })
                .collect(),
            // Manifest V2 lets every page load them.
            Value::Array(_) => vec![Self {
                resources: strings(resources),
                matches: vec!["<all_urls>".into()],
            }],
            _ => Vec::new(),
        }
    }
}

impl Command {
    pub(super) fn read(name: &str, command: &Value, locale: &Locale) -> Self {
        let suggested = &command["suggested_key"];
        Self {
            name: name.to_owned(),
            key: suggested["linux"]
                .as_str()
                .or(suggested["default"].as_str())
                .map(str::to_owned),
            description: locale.text(&command["description"]),
        }
    }
}

impl Locale {
    /// A manifest's string with its messages filled in; empty for anything
    /// that is not a string.
    pub(super) fn text(&self, value: &Value) -> String {
        self.substitute(value.as_str().unwrap_or_default())
    }
}

/// What the extension asks for: named permissions, and the hosts it may
/// reach.
pub(super) struct Permissions {
    pub(super) named: Vec<String>,
    pub(super) hosts: Vec<String>,
}

impl Permissions {
    pub(super) fn read(raw: &Value, manifest_version: u64) -> Self {
        let named = strings(&raw["permissions"]);
        let mut hosts = strings(&raw["host_permissions"]);
        if manifest_version != 2 {
            return Self { named, hosts };
        }
        // Manifest V2 lists hosts among the permissions.
        let (more_hosts, named): (Vec<_>, Vec<_>) = named.into_iter().partition(|p| is_pattern(p));
        hosts.extend(more_hosts);
        Self { named, hosts }
    }
}

/// The content security policies of the extension's own pages, and of the
/// pages it sandboxes.
pub(super) struct Policies {
    pub(super) pages: String,
    pub(super) sandbox: String,
}

impl Policies {
    /// The manifest's own policies win over Chrome's defaults, which also
    /// forbid remote code.
    pub(super) fn read(policy: &Value) -> Self {
        // Manifest V2 has one policy as a string, V3 an object of them.
        let pages = policy.as_str().or(policy["extension_pages"].as_str());
        Self {
            pages: pages
                .unwrap_or("script-src 'self'; object-src 'self'")
                .to_owned(),
            sandbox: filled(&policy["sandbox"]).unwrap_or_else(|| {
                "sandbox allow-scripts allow-forms allow-popups allow-modals; \
                 script-src 'self' 'unsafe-inline' 'unsafe-eval'; child-src 'self';"
                    .to_owned()
            }),
        }
    }
}

/// `value` as a string, unless it is an empty one.
pub(super) fn filled(value: &Value) -> Option<String> {
    let text = value.as_str().filter(|text| !text.is_empty())?;
    Some(text.to_owned())
}
