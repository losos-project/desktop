//! A match pattern taken apart, one scheme each: which web pages it names,
//! and whether another pattern has all of them.

use std::fmt;

use super::manifest::{split_pattern, without_port};

/// Pages of one scheme (`http`, `https` or `file`), and never an
/// extension's: no pattern opens another extension's pages.
#[derive(Debug, PartialEq, Eq)]
pub struct Pattern<'a> {
    scheme: &'a str,
    host: String,
    path: &'a str,
}

impl<'a> Pattern<'a> {
    /// `pattern` as one pattern a scheme: `*` stands for `http` and `https`,
    /// and `<all_urls>` has `file` too. None when it names other pages.
    pub(super) fn pages(pattern: &'a str) -> Vec<Self> {
        let Some((scheme, host, path)) = split_pattern(pattern) else {
            return Vec::new();
        };
        let schemes: &[&str] = match scheme {
            _ if pattern == "<all_urls>" => &["http", "https", "file"],
            "*" => &["http", "https"],
            "http" => &["http"],
            "https" => &["https"],
            "file" => &["file"],
            _ => &[],
        };
        (schemes.iter())
            .map(|&scheme| {
                let host = if scheme == "file" {
                    String::new()
                } else {
                    without_port(host).to_ascii_lowercase()
                };
                Self { scheme, host, path }
            })
            .collect()
    }

    /// Whether every page this one names is `other`'s too. A `*` in this
    /// one's path is read as any character: what `other` has with it there,
    /// it has with anything in its place.
    pub(super) fn is_inside(&self, other: &Pattern) -> bool {
        let host = match other.host.strip_prefix("*.") {
            Some(domain) => self.host == domain || self.host.ends_with(&other.host[1..]),
            None => other.host == "*" || self.host == other.host,
        };
        self.scheme == other.scheme && host && super::manifest::glob_matches(other.path, self.path)
    }

    /// `patterns` as user content lists take them, less those naming no page.
    #[must_use]
    pub fn for_webkit(patterns: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for page in patterns.iter().flat_map(|p| Pattern::pages(p)) {
            let page = page.to_string();
            if !out.contains(&page) {
                out.push(page);
            }
        }
        out
    }
}

impl fmt::Display for Pattern<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}://{}{}", self.scheme, self.host, self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_is_inside_one_that_has_all_its_pages() {
        for (inner, outer, inside) in [
            ("https://*/*", "https://*/*", true),
            ("https://a.example/x", "https://*/*", true),
            ("http://localhost:3000/*", "http://*/*", true),
            ("https://*/*", "https://a.example/*", false),
            ("http://a.example/*", "https://a.example/*", false),
            ("https://a.example/*", "*://*.a.example/*", true),
            ("https://*.b.a.example/*", "https://*.a.example/*", true),
            ("https://*.a.example/*", "https://a.example/*", false),
            ("https://nota.example/*", "https://*.a.example/*", false),
            ("https://A.Example/*", "https://a.example/*", true),
            ("https://a.example/x/*", "https://a.example/x*", true),
            ("https://a.example/*", "https://a.example/x*", false),
            ("https://a.example/*/y", "https://a.example/x/*", false),
            ("file:///home/*", "<all_urls>", true),
        ] {
            let outer = Pattern::pages(outer);
            let found = Pattern::pages(inner)
                .iter()
                .all(|p| outer.iter().any(|o| p.is_inside(o)));
            assert_eq!(found, inside, "{inner}");
        }
    }

    #[test]
    fn only_pages_are_named() {
        let webkit = |p: &str| Pattern::for_webkit(&[p.to_owned()]);
        assert_eq!(
            webkit("<all_urls>"),
            ["http://*/*", "https://*/*", "file:///*"]
        );
        assert_eq!(
            webkit("*://*.a.example:8080/x*"),
            ["http://*.a.example/x*", "https://*.a.example/x*"]
        );
        for none in [
            "chrome-extension://abc/*",
            "chrome-extension://*/*",
            "data:x",
            "tabs",
            "*",
            "://a/",
        ] {
            assert!(webkit(none).is_empty(), "{none}");
        }
    }
}
