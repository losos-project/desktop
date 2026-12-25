//! An app's menu bar, read for the host's global menu, and picks from it.

use app_windows_protocol::{Menu, MenuEntry};
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFBoolean, CFNumber, CFRetained, CFString};

use super::{attribute, children, string};

/// An app's menu bar, less the Apple menu, which is macOS's rather than
/// the app's. Each item's id is its path of indices from the menu bar, which
/// is how `activate_menu` finds it again.
pub fn menus(pid: i32) -> Vec<Menu> {
    let app = unsafe { AXUIElement::new_application(pid) };
    let Some(bar) = attribute(&app, "AXMenuBar") else {
        return Vec::new();
    };
    let Some(bar) = bar.downcast_ref::<AXUIElement>() else {
        return Vec::new();
    };
    children(bar, "AXChildren")
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, top)| {
            let label = string(top, "AXTitle")?;
            let menu = children(top, "AXChildren").into_iter().next()?;
            Some(Menu {
                title: label,
                entries: entries(&menu, &i.to_string(), 0),
            })
        })
        .collect()
}

fn entries(menu: &AXUIElement, path: &str, depth: usize) -> Vec<MenuEntry> {
    children(menu, "AXChildren")
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let path = format!("{path}/{i}");
            let label = string(item, "AXTitle").unwrap_or_default();
            if label.is_empty() {
                return MenuEntry::Separator;
            }
            let submenu = children(item, "AXChildren").into_iter().next();
            // Submenus that fill themselves only when opened (Open Recent
            // and the like) are read as far as they are; a depth limit
            // keeps a pathological app from taking all day.
            if let Some(submenu) = submenu.filter(|_| depth < 4) {
                return MenuEntry::Submenu {
                    label,
                    entries: entries(&submenu, &path, depth + 1),
                };
            }
            let enabled = attribute(item, "AXEnabled")
                .and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
                .unwrap_or(true);
            MenuEntry::Item {
                id: path,
                label,
                shortcut: shortcut(item),
                enabled,
            }
        })
        .collect()
}

/// An item's key equivalent as the host writes shortcuts, Cmd+Shift+S.
fn shortcut(item: &AXUIElement) -> Option<String> {
    let key = string(item, "AXMenuItemCmdChar").filter(|k| !k.trim().is_empty())?;
    // kAXMenuItemModifier*: Shift 1, Option 2, Control 4, and 8 for "no
    // Command", Command being there unless said otherwise.
    let modifiers = attribute(item, "AXMenuItemCmdModifiers")
        .and_then(|v| v.downcast_ref::<CFNumber>().and_then(CFNumber::as_i64))
        .unwrap_or(0);
    let mut out = String::new();
    if modifiers & 4 != 0 {
        out.push_str("Ctrl+");
    }
    if modifiers & 2 != 0 {
        out.push_str("Option+");
    }
    if modifiers & 1 != 0 {
        out.push_str("Shift+");
    }
    if modifiers & 8 == 0 {
        out.insert_str(0, "Cmd+");
    }
    out.push_str(&key.to_uppercase());
    Some(out)
}

/// Picks the menu item at `path` ("2/5", "2/7/1").
pub fn activate_menu(pid: i32, path: &str) -> Result<(), String> {
    let app = unsafe { AXUIElement::new_application(pid) };
    let bar = attribute(&app, "AXMenuBar").ok_or("the app has no menu bar")?;
    let mut element: CFRetained<AXUIElement> = bar
        .downcast::<AXUIElement>()
        .map_err(|_| "the app's menu bar is not an element")?;
    let mut indices = path.split('/').map(|i| {
        i.parse::<usize>()
            .map_err(|_| format!("bad menu item {path}"))
    });
    let first = indices.next().ok_or("empty menu item")??;
    element = children(&element, "AXChildren")
        .into_iter()
        .nth(first)
        .ok_or("no such menu")?;
    for index in indices {
        // Below each title is its menu, and in that the items.
        let menu = children(&element, "AXChildren")
            .into_iter()
            .next()
            .ok_or("no such menu")?;
        element = children(&menu, "AXChildren")
            .into_iter()
            .nth(index?)
            .ok_or("no such menu item")?;
    }
    let error = unsafe { element.perform_action(&CFString::from_str("AXPress")) };
    if error == AXError::Success {
        Ok(())
    } else {
        Err(format!("the menu item did not respond ({error:?})"))
    }
}
