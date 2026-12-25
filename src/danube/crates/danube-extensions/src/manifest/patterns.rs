//! Match patterns and globs: which addresses and paths one names.

/// A match pattern, as opposed to a named permission such as `tabs`.
#[must_use]
pub fn is_pattern(permission: &str) -> bool {
    permission == "<all_urls>" || permission.contains("://")
}

/// The parts of a match pattern: scheme, host and path, each possibly
/// `*`; `None` for one that is not a pattern.
pub(crate) fn split_pattern(pattern: &str) -> Option<(&str, &str, &str)> {
    if pattern == "<all_urls>" {
        return Some(("*", "*", "/*"));
    }
    let (scheme, rest) = pattern.split_once("://")?;
    let (host, path) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/*"),
    };
    Some((scheme, host, path))
}

/// Match patterns as WebKit's user content lists take them: the same
/// shape, less what WebKit refuses (`<all_urls>` spelt out, ports cut).
#[must_use]
pub fn webkit_patterns(patterns: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for pattern in patterns {
        if pattern == "<all_urls>" {
            for p in ["*://*/*", "file:///*"] {
                if !out.iter().any(|o| o == p) {
                    out.push(p.to_owned());
                }
            }
            continue;
        }
        let Some((scheme, host, path)) = split_pattern(pattern) else {
            continue;
        };
        let host = host.split(':').next().unwrap_or(host);
        let p = format!("{scheme}://{host}{path}");
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// `*` in `glob` standing for any run of characters.
#[must_use]
pub fn glob_matches(glob: &str, text: &str) -> bool {
    let mut parts = glob.split('*');
    let first = parts.next().unwrap_or_default();
    if !text.starts_with(first) {
        return false;
    }
    let mut rest = &text[first.len()..];
    let mut last: Option<&str> = None;
    for part in parts {
        last = Some(part);
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    match last {
        // A glob ending in `*` matches whatever is left.
        Some(part) => part.is_empty() || rest.is_empty(),
        None => rest.is_empty(),
    }
}

/// Whether `url` is in `pattern` (`<all_urls>`, `*://*.example.com/*`,
/// `https://example.com/path*`), as Chrome decides it.
#[must_use]
pub fn pattern_matches(pattern: &str, url: &str) -> bool {
    let Some((p_scheme, p_host, p_path)) = split_pattern(pattern) else {
        return false;
    };
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let scheme_ok = match p_scheme {
        "*" => scheme == "http" || scheme == "https",
        s => s.eq_ignore_ascii_case(scheme),
    };
    if !scheme_ok {
        return false;
    }
    let (authority, path) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/"),
    };
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = without_port(host).to_ascii_lowercase();
    let p_host = without_port(p_host).to_ascii_lowercase();
    let host_ok = if p_host == "*" {
        true
    } else if let Some(suffix) = p_host.strip_prefix("*.") {
        host == suffix || host.ends_with(&format!(".{suffix}"))
    } else {
        host == p_host
    };
    host_ok && glob_matches(p_path, path)
}

/// `authority`'s host without a port, whole when it is a bracketed IPv6
/// address (`[::1]:80` gives `[::1]`).
pub(crate) fn without_port(authority: &str) -> &str {
    if authority.starts_with('[') {
        return authority
            .find(']')
            .map_or(authority, |end| &authority[..=end]);
    }
    authority.split(':').next().unwrap_or(authority)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv6_hosts_keep_their_whole_address() {
        assert_eq!(without_port("[2001:db8::1]:8080"), "[2001:db8::1]");
        assert_eq!(without_port("[2001:db8::2]"), "[2001:db8::2]");
        assert_eq!(without_port("example.com:443"), "example.com");
    }

    #[test]
    fn patterns() {
        assert!(pattern_matches("<all_urls>", "https://a.example/x"));
        assert!(pattern_matches(
            "*://*.edupage.org/*",
            "https://login.edupage.org/"
        ));
        assert!(pattern_matches(
            "*://*.edupage.org/*",
            "http://edupage.org/x"
        ));
        assert!(!pattern_matches(
            "*://*.edupage.org/*",
            "https://notedupage.org/"
        ));
        assert!(!pattern_matches("*://*/*", "ftp://a/"));
        assert!(pattern_matches(
            "http://localhost:8080/*",
            "http://localhost:3000/x"
        ));
        assert!(pattern_matches(
            "https://a.example/path/*",
            "https://A.example/path/y?z"
        ));
        assert!(!pattern_matches(
            "https://a.example/path/*",
            "https://a.example/other"
        ));
        assert!(pattern_matches("file:///*", "file:///tmp/x.html"));
        assert_eq!(
            webkit_patterns(&["<all_urls>".into(), "http://localhost:8080/*".into()]),
            vec!["*://*/*", "file:///*", "http://localhost/*"]
        );
        assert!(glob_matches("popup/fonts/*", "popup/fonts/a.woff"));
        assert!(glob_matches("*.wasm", "x/content_bg.wasm"));
        assert!(!glob_matches("a.js", "a.jsx"));
    }
}
