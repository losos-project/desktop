use serde_json::{json, Value};

use super::*;
use crate::extensions::manifest::Locale;

/// The extensions Danube is made to work with, as far as their manifests
/// matter here, and one with nothing.
struct Known;

impl Known {
    fn bitwarden() -> Manifest {
        Self::read(json!({"manifest_version": 3,
            "permissions": ["activeTab", "alarms", "scripting", "storage", "tabs", "webNavigation"],
            "host_permissions": ["https://*/*", "http://*/*"]}))
    }

    fn ublock_lite() -> Manifest {
        Self::read(json!({"manifest_version": 3, "permissions": ["activeTab", "scripting", "storage"],
            "host_permissions": ["<all_urls>"]}))
    }

    fn ublock() -> Manifest {
        Self::read(json!({"manifest_version": 2, "permissions": ["tabs", "webNavigation", "<all_urls>"]}))
    }

    /// Content scripts everywhere, and otherwise only the button.
    fn button() -> Manifest {
        Self::read(json!({"manifest_version": 3, "permissions": ["activeTab"],
            "content_scripts": [{"matches": ["<all_urls>"], "js": ["a.js"]}]}))
    }

    fn one_site() -> Manifest {
        Self::read(json!({"manifest_version": 3, "permissions": ["scripting"],
            "host_permissions": ["*://*.a.example/*", "chrome-extension://*/*"]}))
    }

    fn read(mut raw: Value) -> Manifest {
        raw["name"] = json!("T");
        Manifest::parse(raw, &Locale::default(), None).unwrap()
    }
}

#[test]
fn hosts_decide_which_pages_are_reached() {
    let none = Grants::default();
    for (manifest, url, reached) in [
        (Known::bitwarden(), "https://bank.example/login", true),
        (Known::bitwarden(), "http://localhost:8080/", true),
        (Known::bitwarden(), "file:///etc/passwd", false),
        (Known::ublock_lite(), "https://bank.example/", true),
        (Known::ublock_lite(), "file:///tmp/x.html", true),
        (Known::ublock(), "http://bank.example/", true),
        (Known::ublock(), "chrome-extension://b/popup.html", false),
        (Known::button(), "https://bank.example/", false),
        (Known::one_site(), "https://www.a.example/", true),
        (Known::one_site(), "https://b.example/?x=a.example/", false),
        (Known::one_site(), "chrome-extension://b/popup.html", false),
        (Known::one_site(), "chrome-extension://a/popup.html", false),
        (Known::one_site(), "about:blank", false),
        (Known::one_site(), "", false),
    ] {
        assert_eq!(Access::new("a", &manifest, &none).reaches(1, url), reached, "{url}");
    }
}

#[test]
fn a_press_opens_one_tab_at_one_site() {
    let (button, site) = (Known::button(), Known::one_site());
    let page = "https://bank.example/login";
    let mut grants = Grants::default();
    grants.give("a", &button, 1, page);
    grants.give("b", &site, 1, page);
    let reaches = |grants: &Grants, ext, tab, url| Access::new(ext, &button, grants).reaches(tab, url);
    assert!(reaches(&grants, "a", 1, "https://bank.example/account"));
    assert!(!reaches(&grants, "a", 1, "http://bank.example/"));
    assert!(!reaches(&grants, "a", 1, "https://other.example/"));
    assert!(!reaches(&grants, "a", 2, page));
    assert!(!reaches(&grants, "c", 1, page));
    // Only an extension that asked for `activeTab` is given one.
    assert!(!Access::new("b", &site, &grants).reaches(1, page));

    grants.arrived(1, Some("https://bank.example/next"));
    grants.arrived(2, Some("https://other.example/"));
    assert!(reaches(&grants, "a", 1, page));
    grants.arrived(1, Some("https://other.example/"));
    assert!(!reaches(&grants, "a", 1, page));

    for end in [|g: &mut Grants| g.close(1), |g: &mut Grants| g.unload("a"), |g: &mut Grants| g.arrived(1, None)] {
        grants.give("a", &button, 1, page);
        assert!(reaches(&grants, "a", 1, page));
        end(&mut grants);
        assert!(!reaches(&grants, "a", 1, page));
    }
    // An extension's page is not a site.
    grants.give("a", &button, 1, "chrome-extension://b/x.html");
    assert!(!reaches(&grants, "a", 1, "chrome-extension://b/x.html"));
}

#[test]
fn addresses_are_told_to_who_may_know_them() {
    let none = Grants::default();
    for (manifest, url, told) in [
        (Known::bitwarden(), "file:///home/x.html", true),
        (Known::ublock_lite(), "https://bank.example/", true),
        (Known::ublock_lite(), "chrome-extension://a/dashboard.html", true),
        (Known::ublock_lite(), "chrome-extension://ab/dashboard.html", false),
        (Known::button(), "https://bank.example/", false),
        (Known::button(), "chrome-extension://a/options.html", true),
        (Known::one_site(), "https://a.example/", true),
        (Known::one_site(), "https://b.example/", false),
    ] {
        assert_eq!(Access::new("a", &manifest, &none).may_know(1, url), told, "{url}");
    }
}

#[test]
fn calls_need_their_permission() {
    let none = Grants::default();
    for (manifest, call, missing) in [
        (Known::bitwarden(), "scripting.executeScript", None),
        (Known::bitwarden(), "webNavigation.getAllFrames", None),
        (Known::bitwarden(), "downloads.download", Some("downloads")),
        (Known::ublock_lite(), "scripting.registerContentScripts", None),
        (Known::ublock_lite(), "webNavigation.onCommitted", Some("webNavigation")),
        (Known::ublock(), "scripting.executeScript", None),
        (Known::ublock(), "scripting.insertCSS", None),
        (Known::ublock(), "scripting.registerContentScripts", Some("scripting")),
        (Known::button(), "scripting.executeScript", Some("scripting")),
        (Known::button(), "tabs.query", None),
    ] {
        assert_eq!(Access::new("a", &manifest, &none).missing(call), missing, "{call}");
    }
}

#[test]
fn content_scripts_register_inside_the_hosts() {
    let none = Grants::default();
    for (manifest, matches, covered) in [
        (Known::bitwarden(), vec!["https://*/*", "http://localhost/*"], true),
        (Known::bitwarden(), vec!["*://*/*"], true),
        (Known::bitwarden(), vec!["https://*/*", "chrome-extension://b/*"], false),
        (Known::ublock_lite(), vec!["<all_urls>"], true),
        (Known::ublock_lite(), vec!["*://*.youtube.com/*"], true),
        (Known::one_site(), vec!["https://a.example/*"], true),
        (Known::one_site(), vec!["https://a.example/*", "https://b.example/*"], false),
        (Known::one_site(), vec!["<all_urls>"], false),
        (Known::one_site(), vec!["chrome-extension://b/*"], false),
        (Known::ublock_lite(), vec!["nonsense"], false),
        (Known::ublock_lite(), vec![], false),
    ] {
        let list: Vec<String> = matches.iter().map(ToString::to_string).collect();
        assert_eq!(Access::new("a", &manifest, &none).covers(&list), covered, "{matches:?}");
    }
}

#[test]
fn scripts_are_not_addresses() {
    for script in ["javascript:alert(1)//://", " JavaScript:x", "java\nscript:x", "\u{1}javascript:x://"] {
        assert!(Access::is_script(script), "{script}");
    }
    for address in ["https://a.example/#javascript:", "popup.html", "javascript.html", "about:blank", ""] {
        assert!(!Access::is_script(address), "{address}");
    }
}
