//! An extension's background: the page its scripts or service worker run
//! in, and what waits until it listens.

use serde_json::{json, Value};

use super::{Context, Kind, Loaded, Runtime};
use danube_extensions::manifest::Background;

pub(super) enum Queued {
    Message {
        id: u64,
        message: Value,
        sender: Value,
    },
    Connect {
        port: u64,
        name: String,
        sender: Value,
    },
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

impl Runtime {
    pub(super) fn start_background(&mut self, id: &str) {
        let Some(loaded) = self.loaded(id) else {
            return;
        };
        let url = match &loaded.manifest.background {
            None => return,
            Some(Background::Page(page)) => {
                format!("chrome-extension://{id}/{}", page.trim_start_matches('/'))
            }
            Some(_) => format!("chrome-extension://{id}/_generated_background_page.html"),
        };
        let serial = self.open_view(id, Kind::Background, &url);
        if let Some(loaded) = self.loaded_mut(id) {
            loaded.background = Some(serial);
        }
    }

    /// The page a background's scripts (or service worker) run in.
    pub(super) fn background_page(&self, loaded: &Loaded) -> String {
        let mut html = format!(
            "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{}</title></head><body>\n",
            escape_html(&loaded.manifest.name)
        );
        match &loaded.manifest.background {
            Some(Background::Scripts(scripts)) => {
                for script in scripts {
                    html.push_str(&format!(
                        "<script src=\"/{}\"></script>\n",
                        escape_html(script.trim_start_matches('/'))
                    ));
                }
            }
            Some(Background::ServiceWorker { path, module }) => {
                let kind = if *module { " type=\"module\"" } else { "" };
                html.push_str(&format!(
                    "<script{kind} src=\"/{}\"></script>\n",
                    escape_html(path.trim_start_matches('/'))
                ));
                html.push_str("<script src=\"/_danube_started.js\"></script>\n");
            }
            _ => {}
        }
        html.push_str("</body></html>\n");
        html
    }

    /// The background of `ext` is listening: what waited for it goes.
    pub(super) fn background_ready(&mut self, ext: &str) {
        let queued = match self.loaded_mut(ext) {
            Some(loaded) => {
                loaded.ready = true;
                std::mem::take(&mut loaded.queued)
            }
            None => return,
        };
        let targets: Vec<Context> = self
            .contexts
            .values()
            .filter(|c| c.ext == ext && c.kind == Kind::Background)
            .cloned()
            .collect();
        for item in queued {
            match item {
                Queued::Message {
                    id,
                    message,
                    sender,
                } => {
                    if targets.is_empty() {
                        self.settle(id, None);
                        continue;
                    }
                    if let Some(pending) = self.pending.get_mut(&id) {
                        pending.handled = false;
                        pending.outstanding = targets.iter().map(|c| c.token.clone()).collect();
                        pending.targets = pending.outstanding.clone();
                    }
                    self.dispatch_message(id, message, sender, targets.clone());
                }
                Queued::Connect { port, name, sender } => {
                    self.offer_port(port, name, sender, targets.clone());
                }
            }
        }
    }

    /// runtime.onStartup every start, and runtime.onInstalled the first
    /// time this version of the extension runs.
    pub(super) fn first_run(&mut self, ext: &str) {
        let Some(loaded) = self.loaded(ext) else {
            return;
        };
        let version = loaded.manifest.version.clone();
        let marker = self.data.join(ext).join("version");
        let previous = std::fs::read_to_string(&marker).ok();
        if previous.as_deref() == Some(version.as_str()) {
            if !self.first_views_before {
                self.fire(ext, "runtime", "onStartup", json!([]), false);
            }
            return;
        }
        let _ = std::fs::create_dir_all(marker.parent().expect("under data"));
        let _ = std::fs::write(&marker, &version);
        let details = match previous {
            None => json!({"reason": "install"}),
            Some(old) => json!({"reason": "update", "previousVersion": old}),
        };
        self.fire(ext, "runtime", "onInstalled", json!([details]), false);
    }
}
