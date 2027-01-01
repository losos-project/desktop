//! The Page, Tabs, Navigate, Close Tab and Extensions menus.

use losos_words::t;
use serde_json::{json, Value};

use super::commands::ADDRESS;
use super::PREFIX;
use danube_shared::{ExtensionInfo, Tab, TabId};

/// The menus for a window showing `tabs`, `active` the one in front, with
/// `filters` content blocker rule sets loaded and `extensions` installed.
pub fn menus(tabs: &[Tab], active: Option<TabId>, filters: usize, extensions: &[ExtensionInfo]) -> Value {
    let current = active.and_then(|id| tabs.iter().find(|t| t.id == id));
    // The Page menu says what a toolbar would: disabled items, which the
    // top bar shows and the palette leaves out, then what can be done.
    let address = match current {
        Some(t) if !t.uri.is_empty() && t.uri != "about:blank" => t.uri.clone(),
        _ => t!("New tab").to_owned(),
    };
    let security = current.map(|t| {
        if t.secure {
            t!("Secure")
        } else if t.uri.starts_with("http://") {
            t!("Not secure")
        } else {
            ""
        }
    });
    let blocking = match filters {
        0 => t!("No filter lists compiled yet").to_owned(),
        1 => t!("Ad blocking: 1 filter set").to_owned(),
        n => t!("Ad blocking: %{count} filter sets", count = n),
    };
    let mut page = vec![
        json!({"kind": "item", "id": format!("{PREFIX}info.address"), "label": address, "enabled": false}),
    ];
    if let Some(security) = security.filter(|s| !s.is_empty()) {
        page.push(json!({"kind": "item", "id": format!("{PREFIX}info.security"), "label": security, "enabled": false}));
    }
    page.push(json!({"kind": "item", "id": format!("{PREFIX}info.blocking"), "label": blocking, "enabled": false}));
    page.push(json!({"kind": "separator"}));
    page.push(
        json!({"kind": "item", "id": ADDRESS, "label": t!("Open Address…"), "shortcut": "Ctrl+L"}),
    );
    page.push(json!({"kind": "item", "id": format!("{PREFIX}copy"), "label": t!("Copy Address"), "enabled": current.is_some_and(|t| !t.uri.is_empty())}));
    page.push(json!({"kind": "item", "id": format!("{PREFIX}find"), "label": t!("Find in Page…"), "shortcut": "Ctrl+F", "enabled": current.is_some()}));
    let mut switch = vec![
        json!({"kind": "item", "id": format!("{PREFIX}new"), "label": t!("New Tab"), "shortcut": "Ctrl+T"}),
        json!({"kind": "separator"}),
    ];
    let mut close = Vec::new();
    for tab in tabs {
        let title = if tab.title.is_empty() {
            tab.uri.clone()
        } else {
            tab.title.clone()
        };
        switch
            .push(json!({"kind": "item", "id": format!("{PREFIX}tab.{}", tab.id), "label": title}));
        close.push(json!({"kind": "item", "id": format!("{PREFIX}close.{}", tab.id), "label": t!("Close %{title}", title)}));
    }
    // Next and previous, so the palette cycles tabs as Ctrl+Tab does.
    switch.push(json!({"kind": "separator"}));
    switch.push(json!({"kind": "item", "id": format!("{PREFIX}next"), "label": t!("Next Tab"), "shortcut": "Ctrl+Tab", "enabled": tabs.len() > 1}));
    switch.push(json!({"kind": "item", "id": format!("{PREFIX}previous"), "label": t!("Previous Tab"), "shortcut": "Ctrl+Shift+Tab", "enabled": tabs.len() > 1}));
    let can = |f: fn(&Tab) -> bool| current.is_some_and(f);
    let navigate = vec![
        json!({"kind": "item", "id": format!("{PREFIX}back"), "label": t!("Back"), "shortcut": "Alt+Left", "enabled": can(|t| t.can_go.back)}),
        json!({"kind": "item", "id": format!("{PREFIX}forward"), "label": t!("Forward"), "shortcut": "Alt+Right", "enabled": can(|t| t.can_go.forward)}),
        json!({"kind": "item", "id": format!("{PREFIX}reload"), "label": t!("Reload"), "shortcut": "Ctrl+R"}),
        json!({"kind": "item", "id": format!("{PREFIX}stop"), "label": t!("Stop"), "enabled": can(|t| t.loading)}),
    ];
    // Extensions: each one's toolbar button (its popup or its action), its
    // options page, and whether it runs; what a browser's toolbar and
    // extensions page would hold.
    let mut ext = Vec::new();
    for (n, x) in extensions.iter().enumerate() {
        if n > 0 {
            ext.push(json!({"kind": "separator"}));
        }
        let mut button = json!({"kind": "item", "id": format!("{PREFIX}ext.{}", x.id), "label": x.title, "enabled": x.enabled});
        if let Some(key) = x.commands.iter().find(|c| c.name == "_execute_action" || c.name == "_execute_browser_action").and_then(|c| c.key.clone()) {
            button["shortcut"] = json!(key);
        }
        ext.push(button);
        if x.options {
            ext.push(json!({"kind": "item", "id": format!("{PREFIX}extoptions.{}", x.id), "label": t!("%{name} Options", name = x.name), "enabled": x.enabled}));
        }
        let toggle = if x.enabled {
            t!("Disable %{name}", name = x.name)
        } else {
            t!("Enable %{name}", name = x.name)
        };
        ext.push(
            json!({"kind": "item", "id": format!("{PREFIX}exttoggle.{}", x.id), "label": toggle}),
        );
    }
    if extensions.is_empty() {
        ext.push(json!({"kind": "item", "id": format!("{PREFIX}info.extensions"), "label": t!("No extensions installed"), "enabled": false}));
        ext.push(json!({"kind": "item", "id": format!("{PREFIX}info.install"), "label": t!("Install one with: danube install-extension FILE"), "enabled": false}));
    }
    json!([
        {"title": t!("Page"), "entries": page},
        {"title": t!("Tabs"), "entries": switch},
        {"title": t!("Navigate"), "entries": navigate},
        {"title": t!("Close Tab"), "entries": close},
        {"title": t!("Extensions"), "entries": ext},
    ])
}
