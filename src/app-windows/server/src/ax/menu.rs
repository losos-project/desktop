//! An app's menu bar, read for the host's global menu, and picks from it.

use app_windows_protocol::{Menu, MenuEntry};
use macos_calls::accessibility::Element;

/// An app's menu bar, less the Apple menu, which is macOS's rather than
/// the app's. Each item's id is its path of indices from the menu bar, which
/// is how `activate_menu` finds it again.
pub fn menus(pid: i32) -> Vec<Menu> {
    let Some(bar) = Element::application(pid).element("AXMenuBar") else {
        return Vec::new();
    };
    bar.elements("AXChildren")
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, top)| {
            let label = top.text("AXTitle")?;
            let menu = top.elements("AXChildren").into_iter().next()?;
            Some(Menu {
                title: label,
                entries: entries(&menu, &i.to_string(), 0),
            })
        })
        .collect()
}

fn entries(menu: &Element, path: &str, depth: usize) -> Vec<MenuEntry> {
    menu.elements("AXChildren")
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let path = format!("{path}/{i}");
            let label = item.text("AXTitle").unwrap_or_default();
            if label.is_empty() {
                return MenuEntry::Separator;
            }
            let submenu = item.elements("AXChildren").into_iter().next();
            // Submenus that fill themselves only when opened (Open Recent
            // and the like) are read as far as they are; a depth limit
            // keeps a pathological app from taking all day.
            if let Some(submenu) = submenu.filter(|_| depth < 4) {
                return MenuEntry::Submenu {
                    label,
                    entries: entries(&submenu, &path, depth + 1),
                };
            }
            let enabled = item.flag("AXEnabled").unwrap_or(true);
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
fn shortcut(item: &Element) -> Option<String> {
    let key = item
        .text("AXMenuItemCmdChar")
        .filter(|k| !k.trim().is_empty())?;
    // kAXMenuItemModifier*: Shift 1, Option 2, Control 4, and 8 for "no
    // Command", Command being there unless said otherwise.
    let modifiers = item.number("AXMenuItemCmdModifiers").unwrap_or(0);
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
    let bar = Element::application(pid)
        .element("AXMenuBar")
        .ok_or("the app has no menu bar")?;
    let mut indices = path.split('/').map(|i| {
        i.parse::<usize>()
            .map_err(|_| format!("bad menu item {path}"))
    });
    let first = indices.next().ok_or("empty menu item")??;
    let mut element = bar
        .elements("AXChildren")
        .into_iter()
        .nth(first)
        .ok_or("no such menu")?;
    for index in indices {
        // Below each title is its menu, and in that the items.
        let menu = element
            .elements("AXChildren")
            .into_iter()
            .next()
            .ok_or("no such menu")?;
        element = menu
            .elements("AXChildren")
            .into_iter()
            .nth(index?)
            .ok_or("no such menu item")?;
    }
    element
        .perform("AXPress")
        .map_err(|e| format!("the menu item did not respond ({e})"))
}
