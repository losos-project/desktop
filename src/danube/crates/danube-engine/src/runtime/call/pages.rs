//! Downloads, the offscreen document, permissions and a tab's frames.

use serde_json::{json, Value};

use super::{done, fail, unavailable, value, Answer};
use crate::runtime::{Context, Engine, Kind, Reply, Runtime};
use danube_extensions::manifest::{strings, Manifest};

impl Runtime {
    /// chrome.downloads, offscreen, permissions and webNavigation.
    pub(super) fn pages_call(
        &mut self,
        e: &Engine,
        ctx: &Context,
        method: &str,
        args: &Value,
        reply: Reply,
    ) -> Answer {
        let a = |n: usize| &args[n];
        let ext = ctx.ext.clone();
        match method {
            "downloads.download" => self.start_download(e, ctx, a(0), reply),
            "offscreen.createDocument" => {
                if self.loaded(&ext).and_then(|l| l.offscreen).is_some() {
                    return fail(reply, "Only a single offscreen document may be created.");
                }
                let Some(url) = a(0)["url"].as_str() else {
                    return fail(reply, "offscreen.createDocument needs a url");
                };
                let url = Self::absolute(&ext, url);
                let serial = self.open_view(&ext, Kind::Offscreen, &url);
                if let Some(loaded) = self.loaded_mut(&ext) {
                    loaded.offscreen = Some(serial);
                }
                if let Some(view) = self.views.iter_mut().find(|v| v.serial == serial) {
                    view.waiting = Some(reply);
                }
                Answer::Later
            }
            "offscreen.closeDocument" => {
                match self.loaded(&ext).and_then(|l| l.offscreen) {
                    Some(serial) => self.close_view(serial),
                    None => return fail(reply, "No current offscreen document."),
                }
                done(reply)
            }
            "offscreen.hasDocument" => value(
                reply,
                json!(self.loaded(&ext).and_then(|l| l.offscreen).is_some()),
            ),
            "permissions.contains" | "permissions.request" => {
                let Some(loaded) = self.loaded(&ext) else {
                    return fail(reply, "no such extension");
                };
                let has = grants(&loaded.manifest, a(0));
                value(reply, json!(has))
            }
            "permissions.getAll" => {
                let Some(loaded) = self.loaded(&ext) else {
                    return fail(reply, "no such extension");
                };
                value(
                    reply,
                    json!({"permissions": loaded.manifest.permissions, "origins": loaded.manifest.host_permissions}),
                )
            }
            "webNavigation.getAllFrames" => {
                let Some(tab) = a(0)["tabId"].as_u64() else {
                    return fail(reply, "getAllFrames needs a tab id");
                };
                value(reply, json!(self.frames_json(e, &ext, tab)))
            }
            "webNavigation.getFrame" => {
                let Some(tab) = a(0)["tabId"].as_u64() else {
                    return fail(reply, "getFrame needs a tab id");
                };
                let frame = a(0)["frameId"].as_u64().unwrap_or(0);
                let found = self
                    .frames_json(e, &ext, tab)
                    .into_iter()
                    .find(|f| f["frameId"].as_u64() == Some(frame));
                value(reply, found.unwrap_or(Value::Null))
            }
            _ => unavailable(reply, method),
        }
    }

    /// Starts the download `options` ask for, from the context's own page.
    fn start_download(
        &mut self,
        e: &Engine,
        ctx: &Context,
        options: &Value,
        reply: Reply,
    ) -> Answer {
        let Some(url) = options["url"].as_str() else {
            return fail(reply, "downloads.download needs a url");
        };
        let page = match ctx.view {
            Some(serial) => self.view(serial).map(|v| v.page.clone()),
            None => ctx.tab.and_then(|id| e.page(id)).cloned(),
        };
        let Some(page) = page else {
            return fail(reply, "the context's page is gone");
        };
        if let Some(name) = options["filename"].as_str() {
            self.download_names.insert(url.to_owned(), name.to_owned());
        }
        let id = self.next_download;
        self.next_download += 1;
        // WebKit holds the download while it runs; run.rs hears of it.
        drop(page.download_uri(url));
        let item = json!({"id": id, "url": url, "filename": options["filename"].as_str().unwrap_or(""), "state": "in_progress", "paused": false, "canResume": false, "bytesReceived": 0, "totalBytes": -1, "fileSize": -1, "exists": true, "incognito": false, "danger": "safe", "mime": "", "startTime": "", "referrer": ""});
        self.fire(&ctx.ext, "downloads", "onCreated", json!([item]), false);
        value(reply, json!(id))
    }
}

/// Whether `manifest` has every permission and host `asked` for.
fn grants(manifest: &Manifest, asked: &Value) -> bool {
    let permissions = strings(&asked["permissions"]);
    let origins = strings(&asked["origins"]);
    permissions.iter().all(|p| manifest.has_permission(p))
        && origins.iter().all(|origin| {
            manifest.host_permissions.contains(origin)
                || manifest.optional_permissions.contains(origin)
                || manifest.allows_host(origin)
        })
}
