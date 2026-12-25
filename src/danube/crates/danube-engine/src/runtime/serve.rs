//! The `chrome-extension://<id>/` scheme: an extension's files, and which of
//! them a web page may have.

use tracing::{debug, trace};

use super::Runtime;
use danube_extensions::{inline, mime::content_type, store};
use danube_webkit::URISchemeRequest;

/// `chrome-extension://<id>/<path>` taken apart; the query and fragment go.
pub(super) fn split_uri(uri: &str) -> Option<(&str, &str)> {
    let rest = uri.strip_prefix("chrome-extension://")?;
    let rest = rest.split(['?', '#']).next()?;
    let (id, path) = rest.split_once('/').unwrap_or((rest, ""));
    Some((id, path))
}

impl Runtime {
    /// Lets every tab's pages load the extensions' web-accessible files.
    /// WebKit refuses a page's no-cors load into a custom scheme (a
    /// content script's `<script src>` or `<img>` of such a file) from any
    /// origin not allowed to reach it, and these patterns are that
    /// allowance; serve() still refuses what is not meant for the page
    /// asking. Other files stay out of a web page's reach, as in Chrome.
    pub(super) fn allow_accessible(&self) {
        let patterns: Vec<String> = (self.loaded.iter())
            .flat_map(|l| {
                l.manifest.accessible_resources().map(move |r| {
                    format!("chrome-extension://{}/{}", l.id, r.trim_start_matches('/'))
                })
            })
            .collect();
        for page in self.pages.values() {
            page.set_cors_allowlist(&patterns);
        }
    }

    pub(super) fn serve(&self, request: &URISchemeRequest) {
        let uri = request.uri();
        let Some((id, path)) = split_uri(&uri) else {
            request.finish_error("not an extension address");
            return;
        };
        let Some(loaded) = self.loaded(id) else {
            request.finish_error("no such extension");
            return;
        };
        let path = path.trim_start_matches('/');
        let prefix = format!("chrome-extension://{id}/");
        // The page in the view: an extension's own (a popup, an options
        // page in a tab) or a web page an extension's frame is in.
        let top = request.web_view().map(|v| v.uri()).unwrap_or_default();
        // Who asks: the document the request is for, by its Referer, else
        // the page in the view. An extension's own document may have
        // anything; a web page only what the manifest makes web-accessible
        // to it, as in Chrome.
        let referer = request.header("Referer").filter(|r| !r.is_empty());
        let asker = referer.clone().unwrap_or_else(|| top.clone());
        let own = asker.starts_with(&prefix);
        let accessible = own || loaded.manifest.is_accessible(path, &asker);
        let html = content_type(path) == "text/html";
        trace!(%uri, %asker, "an extension file was asked for");
        // WebKit sends a Referer for a web page's requests and none for an
        // extension document's, so a file is refused only when a web page
        // asks for it, and other files reach a web page only through the
        // patterns allow_accessible() sets. A page, which a frame in a web
        // page may load with no Referer, is judged by the tab's page too.
        if !accessible && (html || referer.is_some()) {
            debug!(%uri, %asker, "refused a file that is not web-accessible");
            request.finish(403, "text/plain", &[], b"This file is not web-accessible");
            return;
        }
        let mut headers: Vec<(String, String)> = Vec::new();
        if accessible && !own {
            headers.push(("Access-Control-Allow-Origin".into(), "*".into()));
        }
        if path == "_generated_background_page.html" {
            let csp = "script-src 'self' 'unsafe-eval' 'wasm-unsafe-eval' blob:; object-src 'self'";
            headers.push(("Content-Security-Policy".into(), csp.into()));
            request.finish(
                200,
                "text/html",
                &headers,
                self.background_page(loaded).as_bytes(),
            );
            return;
        }
        if path == "_danube_started.js" {
            request.finish(
                200,
                "text/javascript",
                &headers,
                b"if (globalThis.__danube && __danube.swStarted) __danube.swStarted();",
            );
            return;
        }
        let Ok(relative) = store::safe_relative(path) else {
            request.finish(404, "text/plain", &[], b"Not found");
            return;
        };
        let Some(file) = store::contained(&loaded.dir, &relative.to_string_lossy()) else {
            request.finish(404, "text/plain", &[], b"Not found");
            return;
        };
        match std::fs::read(&file) {
            Ok(body) => {
                let mut body = body;
                if html {
                    let mut csp = if loaded.manifest.is_sandboxed(path) {
                        loaded.manifest.sandbox_csp.clone()
                    } else {
                        loaded.manifest.csp.clone()
                    };
                    // A sandboxed page in a web page could not load its own
                    // files (inline.rs says why), so they come in it.
                    if loaded.manifest.is_sandboxed(path) && !top.starts_with(&prefix) {
                        let (page, hashes) = inline::inline(
                            &String::from_utf8_lossy(&body),
                            &loaded.dir,
                            &prefix,
                            path,
                        );
                        csp = inline::allow_scripts(&csp, &hashes);
                        body = page.into_bytes();
                    }
                    headers.push(("Content-Security-Policy".into(), csp));
                }
                request.finish(200, content_type(path), &headers, &body);
            }
            Err(_) => {
                debug!(%uri, "an extension asked for a file it does not have");
                request.finish(404, "text/plain", &[], b"Not found");
            }
        }
    }
}
