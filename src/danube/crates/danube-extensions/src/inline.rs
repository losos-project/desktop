//! A sandboxed extension page framed by a web page, with the extension's
//! own scripts and style sheets written into it.
//!
//! A sandboxed page has an opaque origin, and WebKit lets an opaque
//! document load nothing from a custom scheme unless the top page is of
//! that scheme too (`CachedResourceLoader`'s
//! isNoCorsCrossOriginRequestToURLSchemeHandler). Chrome loads them, and
//! extensions frame such pages in web pages (Bitwarden's in-page menu is
//! one, sandboxed by its frame's own `sandbox` attribute, which no header
//! can lift). So the page arrives with its scripts and style sheets in it
//! and stays sandboxed; its content security policy allows the scripts by
//! hash. A style sheet its scripts add later, by address, is swapped for a
//! `data:` copy carried in the page: the style sheets beside it are.

mod sheets;
mod tag;

use std::fs;
use std::path::Path;

use base64::Engine as _;
use sha2::{Digest, Sha256};

use super::store::safe_relative;
use sheets::{sheets_script, urls};
use tag::{attr, attributes, escape};

/// `html`, the page at `page` (a path in the extension at `dir`, whose
/// address starts with `base`), with each of the extension's own
/// `<script src>` and style sheet `<link>` replaced by its contents; and
/// the `'sha256-…'` sources its scripts need in `script-src`.
#[must_use]
pub fn inline(html: &str, dir: &Path, base: &str, page: &str) -> (String, Vec<String>) {
    let mut out = String::with_capacity(html.len());
    let mut deferred = String::new();
    let mut hashes = Vec::new();
    let mut rest = html;
    let hash = |code: &str| {
        format!(
            "'sha256-{}'",
            base64::engine::general_purpose::STANDARD.encode(Sha256::digest(code.as_bytes()))
        )
    };
    // The swap goes before the page's own scripts, at the head's start.
    let mut swap = sheets_script(dir, base, page).map(|code| {
        hashes.push(hash(&code));
        format!("<script>{code}</script>")
    });
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..=end];
        let lower = tag.to_ascii_lowercase();
        if lower.starts_with("<script") {
            let attrs = attributes(&tag[7..tag.len() - 1]);
            let close = rest[end + 1..]
                .to_ascii_lowercase()
                .find("</script>")
                .map(|c| end + 1 + c + "</script>".len());
            let file = attr(&attrs, "src")
                .and_then(|src| resolve(base, page, src))
                .and_then(|path| read(dir, &path));
            if let (Some(close), Some(code)) = (close, file) {
                let code = String::from_utf8_lossy(&code)
                    .replace("</script", "<\\/script")
                    .replace("</SCRIPT", "<\\/SCRIPT");
                hashes.push(hash(&code));
                let kind = attr(&attrs, "type")
                    .map(|t| format!(" type=\"{}\"", escape(t)))
                    .unwrap_or_default();
                let script = format!("<script{kind}>{code}</script>");
                // An inline script runs where it stands; one that was to
                // wait for the document (`defer`, or a module) goes last.
                let waits = attr(&attrs, "defer").is_some()
                    || attr(&attrs, "type").is_some_and(|t| t.eq_ignore_ascii_case("module"));
                if waits {
                    deferred.push_str(&script);
                } else {
                    out.push_str(&script);
                }
                rest = &rest[close..];
                continue;
            }
        } else if lower.starts_with("<link") {
            let attrs = attributes(&tag[5..tag.len() - 1]);
            let sheet = attr(&attrs, "rel").is_some_and(|r| {
                r.split_whitespace()
                    .any(|w| w.eq_ignore_ascii_case("stylesheet"))
            });
            let file = attr(&attrs, "href").and_then(|href| resolve(base, page, href));
            if let (true, Some(path)) = (sheet, file) {
                if let Some(css) = read(dir, &path) {
                    out.push_str("<style>");
                    out.push_str(&urls(&String::from_utf8_lossy(&css), dir, base, &path));
                    out.push_str("</style>");
                    rest = &rest[end + 1..];
                    continue;
                }
            }
        } else if lower.starts_with("</body") {
            out.push_str(&deferred);
            deferred.clear();
        }
        out.push_str(tag);
        rest = &rest[end + 1..];
        if lower.starts_with("<head") {
            out.push_str(&swap.take().unwrap_or_default());
        }
    }
    out.push_str(rest);
    out.push_str(&deferred);
    // A page with no head of its own gets it at the end; its scripts that
    // ran earlier had no sheets to swap.
    out.push_str(&swap.unwrap_or_default());
    (out, hashes)
}

/// `csp` with `sources` added to the directive scripts are judged by.
pub fn allow_scripts(csp: &str, sources: &[String]) -> String {
    if sources.is_empty() {
        return csp.to_owned();
    }
    let directives: Vec<&str> = csp
        .split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .collect();
    let name = |d: &str| {
        d.split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    // script-src if there is one, else default-src stands for it; with
    // neither, scripts are not restricted.
    let target = if directives.iter().any(|d| name(d) == "script-src") {
        "script-src"
    } else if directives.iter().any(|d| name(d) == "default-src") {
        "default-src"
    } else {
        return csp.to_owned();
    };
    directives
        .iter()
        .map(|d| {
            if name(d) == target {
                format!("{d} {}", sources.join(" "))
            } else {
                (*d).to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// `reference`, as written in the file at `from`, as a path in the
/// extension; `None` for anything outside it (another site, `data:`).
fn resolve(base: &str, from: &str, reference: &str) -> Option<String> {
    let reference = reference.split(['?', '#']).next()?;
    let joined = if let Some(path) = reference.strip_prefix(base) {
        path.to_owned()
    } else if reference.contains(':') || reference.starts_with("//") || reference.is_empty() {
        return None;
    } else if let Some(path) = reference.strip_prefix('/') {
        path.to_owned()
    } else {
        let folder = from.rsplit_once('/').map_or("", |(f, _)| f);
        format!("{folder}/{reference}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

fn read(dir: &Path, path: &str) -> Option<Vec<u8>> {
    fs::read(dir.join(safe_relative(path).ok()?)).ok()
}

#[cfg(test)]
mod tests;
