//! A window's menu bar, for programs that have the classic kind (Notepad's
//! predecessors, Paint, File Explorer's older siblings, most installers):
//! read as the global menu derisk shows, and picked by the command ID Windows
//! gives each item, as the program would receive it from a click.
//!
//! Programs that draw their own menus (browsers, Office's ribbon, Store apps)
//! have none to read, and send nothing.

use app_windows_protocol::{Menu, MenuEntry};
use windows::core::PWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuItemCount, GetMenuItemInfoW, PostMessageW, HMENU, MENUITEMINFOW, MFS_DISABLED,
    MFS_GRAYED, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU,
    WM_COMMAND,
};

use crate::tracker::Geometry;

/// The menus of a window, or none.
pub fn read(window: u32) -> Vec<Menu> {
    let bar = unsafe { GetMenu(Geometry::handle_of(window)) };
    if bar.0.is_null() {
        return Vec::new();
    }
    entries(bar, 0)
        .into_iter()
        .filter_map(|entry| match entry {
            MenuEntry::Submenu { label, entries } => Some(Menu {
                title: label,
                entries,
            }),
            _ => None,
        })
        .collect()
}

/// Depth is limited so a menu that contains itself ends.
fn entries(menu: HMENU, depth: u32) -> Vec<MenuEntry> {
    let count = unsafe { GetMenuItemCount(Some(menu)) };
    if count <= 0 || depth > 8 {
        return Vec::new();
    }
    (0..count as u32)
        .filter_map(|position| {
            let mut text = [0u16; 256];
            let mut info = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_ID | MIIM_STRING | MIIM_SUBMENU | MIIM_FTYPE | MIIM_STATE,
                dwTypeData: PWSTR(text.as_mut_ptr()),
                cch: text.len() as u32 - 1,
                ..Default::default()
            };
            unsafe { GetMenuItemInfoW(menu, position, true, &mut info) }.ok()?;
            if info.fType.0 & MFT_SEPARATOR.0 != 0 {
                return Some(MenuEntry::Separator);
            }
            let full = String::from_utf16_lossy(&text[..info.cch as usize]);
            // "&Save\tCtrl+S": the underlined letter, then the shortcut.
            let (label, shortcut) = match full.split_once('\t') {
                Some((l, s)) => (l.to_owned(), Some(s.to_owned())),
                None => (full, None),
            };
            let label = label
                .replace("&&", "\u{0}")
                .replace('&', "")
                .replace('\u{0}', "&");
            if info.hSubMenu.0.is_null() {
                Some(MenuEntry::Item {
                    id: info.wID.to_string(),
                    label,
                    shortcut,
                    enabled: info.fState.0 & (MFS_DISABLED.0 | MFS_GRAYED.0) == 0,
                })
            } else {
                Some(MenuEntry::Submenu {
                    label,
                    entries: entries(info.hSubMenu, depth + 1),
                })
            }
        })
        .collect()
}

/// Picks an item, by the ID [`read`] gave it.
pub fn activate(window: u32, item: &str) -> Result<(), String> {
    let id: usize = item.parse().map_err(|_| format!("no menu item {item}"))?;
    unsafe {
        PostMessageW(
            Some(Geometry::handle_of(window)),
            WM_COMMAND,
            WPARAM(id & 0xFFFF),
            LPARAM(0),
        )
    }
    .map_err(|e| e.to_string())
}
