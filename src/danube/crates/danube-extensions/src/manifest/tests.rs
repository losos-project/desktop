use serde_json::{json, Value};

use super::*;

fn parse(raw: Value) -> Manifest {
    Manifest::parse(raw, &Locale::default(), None).unwrap()
}

#[test]
fn v2_hosts_come_from_permissions() {
    let m = parse(json!({
        "manifest_version": 2, "name": "T", "version": "1",
        "permissions": ["storage", "*://*.edupage.org/*", "<all_urls>"],
        "background": {"scripts": ["a.js", "b.js"], "persistent": false},
        "browser_action": {"default_title": "Open"},
        "web_accessible_resources": ["sidebar.html", "x/*.wasm"],
    }));
    assert_eq!(m.permissions, vec!["storage"]);
    assert_eq!(
        m.host_permissions,
        vec!["*://*.edupage.org/*", "<all_urls>"]
    );
    assert_eq!(
        m.background,
        Some(Background::Scripts(vec!["a.js".into(), "b.js".into()]))
    );
    assert_eq!(m.action.as_ref().unwrap().title, "Open");
    assert!(m.is_accessible("sidebar.html", "https://x.edupage.org/a"));
    assert!(m.is_accessible("x/content_bg.wasm", "http://anything/"));
    assert!(!m.is_accessible("background.js", "https://x.edupage.org/"));
    assert!(m.allows_host("https://api.edupage.org/x?y"));
    assert_eq!(m.csp, "script-src 'self'; object-src 'self'");
}

#[test]
fn v3_shape() {
    let m = parse(json!({
        "manifest_version": 3, "name": "T", "version": "1",
        "host_permissions": ["https://*/*"],
        "background": {"service_worker": "sw.js", "type": "module"},
        "action": {"default_popup": "popup.html"},
        "options_ui": {"page": "options.html"},
        "content_security_policy": {"extension_pages": "script-src 'self' 'wasm-unsafe-eval'; object-src 'self'"},
        "web_accessible_resources": [{"resources": ["menu.html"], "matches": ["<all_urls>"]}],
        "commands": {"_execute_action": {"suggested_key": {"default": "Ctrl+Shift+Y", "linux": "Ctrl+Shift+U"}}},
    }));
    assert_eq!(
        m.background,
        Some(Background::ServiceWorker {
            path: "sw.js".into(),
            module: true
        })
    );
    assert_eq!(
        m.action.as_ref().unwrap().popup.as_deref(),
        Some("popup.html")
    );
    assert_eq!(m.action.as_ref().unwrap().title, "T");
    assert_eq!(m.options_page.as_deref(), Some("options.html"));
    assert!(m.csp.contains("wasm-unsafe-eval"));
    assert!(m.is_accessible("menu.html", "http://a.example/"));
    assert!(!m.is_accessible("menu.html", "file:///tmp/x.html"));
    assert_eq!(m.commands[0].key.as_deref(), Some("Ctrl+Shift+U"));
    assert!(!m.allows_host("http://a.example/"));
    assert!(m.allows_host("https://a.example/"));
}

#[test]
fn ids_are_chromes() {
    // Bitwarden's id in the Chrome Web Store comes from this key, the
    // one its .crx header carries.
    let m = parse(
        json!({"manifest_version": 3, "name": "Bitwarden", "version": "1",
        "key": "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAmqKbvreshyXRuN2gikeR1idqR6KL0Di89JZcMyD4bjJRZVmQO7aznSGSALIHzSAUGYocUYBNDOP5QAhImxXyQ1qG8+goXs93v9GzrNJETdVuCEhqBggC4/DFabryJZDiKvZ2Jl0DM7MsWdoybZPwrj70V3aJ/nVNOMkf868scNTMliwitCqqjT5baTANsG0DkZWQExD4lSXzSZHH9MEO8q0iZ7RRlNuGRBAkZgNV8FwZRsPKm/rwQ9dy3VpgLcmLp5GiMt+kAEncqKAkuRYnhVXXBsKqIyYTMjHSLkLnpfFySyOPLBdS617i/PGNiP/MT6Xy6z//v5NozUgaAZ4gJQIDAQAB"}),
    );
    assert_eq!(m.id(), "nngceckbapebfimnlniiiahkandclblb");
    let n = parse(json!({"manifest_version": 2, "name": "AIPage", "version": "1"}));
    assert_eq!(n.id().len(), 32);
    assert!(n.id().chars().all(|c| ('a'..='p').contains(&c)));
}

#[test]
fn policies_are_the_manifests_or_chromes() {
    let v2 = parse(json!({
        "manifest_version": 2, "name": "T",
        "content_security_policy": "script-src 'self' https://a.example",
    }));
    assert_eq!(v2.csp, "script-src 'self' https://a.example");
    assert!(v2.sandbox_csp.starts_with("sandbox allow-scripts"));
    let v3 = parse(json!({
        "manifest_version": 3, "name": "T",
        "content_security_policy": {"sandbox": "sandbox"},
    }));
    assert_eq!(v3.csp, "script-src 'self'; object-src 'self'");
    assert_eq!(v3.sandbox_csp, "sandbox");
}
