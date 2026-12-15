//! A window's menu bar, read through UI Automation as the global menu
//! derisk shows, and picked by the path of names that leads to an item.
//!
//! Only what the program shows UI Automation is read: classic menu bars
//! show their titles, and the items of a menu once it has been opened;
//! programs that draw their own menus show whatever they choose to. A
//! window whose menus have no items to show gets no menu at all.

use app_windows_protocol::{Menu, MenuEntry};
use uiautomation::core::{UIAutomation, UIElement};
use uiautomation::patterns::{UIExpandCollapsePattern, UIInvokePattern};
use uiautomation::types::{ControlType, TreeScope, UIProperty};

use crate::uia::Desktop;

/// The menus of windows.
pub struct Menus;

impl Menus {
    /// Between the names of a path: a character no menu uses.
    fn separator() -> char {
        '\u{1f}'
    }

    fn items(automation: &UIAutomation, parent: &UIElement) -> Vec<UIElement> {
        let kind = automation.create_property_condition(
            UIProperty::ControlType,
            (ControlType::MenuItem as i32).into(),
            None,
        );
        kind.and_then(|kind| parent.find_all(TreeScope::Children, &kind))
            .unwrap_or_default()
    }

    fn bar(desktop: &Desktop, window: u32) -> Option<UIElement> {
        let automation = desktop.automation();
        let kind = automation
            .create_property_condition(
                UIProperty::ControlType,
                (ControlType::MenuBar as i32).into(),
                None,
            )
            .ok()?;
        desktop
            .window(window)
            .ok()?
            .find_first(TreeScope::Descendants, &kind)
            .ok()
    }

    /// An item and what is under it, as menu entries; the path is its own.
    fn entry(automation: &UIAutomation, item: &UIElement, path: &str, depth: u32) -> MenuEntry {
        let label = item.get_name().unwrap_or_default();
        let path = format!("{path}{label}");
        let below = Self::items(automation, item);
        if below.is_empty() || depth > 4 {
            return MenuEntry::Item {
                id: path,
                label,
                shortcut: item.get_accelerator_key().ok().filter(|k| !k.is_empty()),
                enabled: item.is_enabled().unwrap_or(true),
            };
        }
        let separator = Self::separator();
        let prefix = format!("{path}{separator}");
        MenuEntry::Submenu {
            label,
            entries: below
                .iter()
                .map(|i| Self::entry(automation, i, &prefix, depth + 1))
                .collect(),
        }
    }

    /// The menus of a window, or none.
    pub fn read(window: u32) -> Vec<Menu> {
        let Ok(desktop) = Desktop::new() else {
            return Vec::new();
        };
        let Some(bar) = Self::bar(&desktop, window) else {
            return Vec::new();
        };
        let automation = desktop.automation();
        let menus: Vec<Menu> = Self::items(automation, &bar)
            .iter()
            .filter_map(|title| match Self::entry(automation, title, "", 0) {
                MenuEntry::Submenu { label, entries } => Some(Menu {
                    title: label,
                    entries,
                }),
                _ => None,
            })
            .collect();
        menus
    }

    /// Picks an item, by the path [`Menus::read`] gave it.
    ///
    /// # Errors
    ///
    /// When the window has no such item or it cannot be picked.
    pub fn activate(window: u32, item: &str) -> Result<(), String> {
        let desktop = Desktop::new()?;
        let mut at = Self::bar(&desktop, window).ok_or("the window has no menu bar")?;
        for name in item.split(Self::separator()) {
            let found = Self::items(desktop.automation(), &at)
                .into_iter()
                .find(|i| i.get_name().is_ok_and(|n| n == name))
                .ok_or_else(|| format!("no menu item {name}"))?;
            // Opening a menu shows the items under it.
            if let Ok(open) = found.get_pattern::<UIExpandCollapsePattern>() {
                let _ = open.expand();
            }
            at = found;
        }
        at.get_pattern::<UIInvokePattern>()
            .and_then(|pattern| pattern.invoke())
            .map_err(|e| format!("picking {item}: {e}"))
    }
}
