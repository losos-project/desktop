//! The menus of the guest's apps.

use serde::{Deserialize, Serialize};

/// One entry in an app's menus, in the shape derisk's global menu takes
/// (derisk's crates/derisk-actions/src/menu.rs), so the host can hand it on as is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MenuEntry {
    Item {
        id: String,
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shortcut: Option<String>,
        #[serde(default = "enabled")]
        enabled: bool,
    },
    Submenu {
        label: String,
        entries: Vec<MenuEntry>,
    },
    Separator,
}

fn enabled() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Menu {
    pub title: String,
    pub entries: Vec<MenuEntry>,
}

/// The menus of the app a window belongs to, sent when that window is
/// focused and whenever they change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Menus {
    pub window: u32,
    pub menus: Vec<Menu>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActivateMenu {
    pub window: u32,
    pub item: String,
}
