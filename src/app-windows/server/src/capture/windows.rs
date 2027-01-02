//! The apps' windows as the host sees them, and telling watching clients what
//! became of them.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use app_server_core::{Hub, Tracked};
use app_windows_protocol::{Message, WindowInfo, WindowKind, WindowRef};

use super::kinds::{kind_for_layer, sheet_of, SMALLEST};
use super::list::Listed;
use crate::apps;

/// Apps whose windows are macOS's own furniture, never an app's window: the
/// Dock, the menu bar's extras, notifications, Spotlight, the wallpaper.
const FURNITURE: &[&str] = &[
    "com.apple.dock",
    "com.apple.WindowManager",
    "com.apple.controlcenter",
    "com.apple.systemuiserver",
    "com.apple.notificationcenterui",
    "com.apple.Spotlight",
    "com.apple.loginwindow",
    "com.apple.TextInputMenuAgent",
    "com.apple.TextInputSwitcher",
    "com.apple.wallpaper.agent",
    "com.apple.screencaptureui",
    "com.apple.ScreenContinuity",
    "com.apple.universalcontrol",
    apps::OWN_BUNDLE,
];

/// The windows to show, by window number, each with its app's process.
pub(super) type Current = BTreeMap<u32, (WindowInfo, i32)>;

/// The windows of `listed` that are an app's own or pop up over one.
/// `bundles` remembers which app each process is.
pub(super) fn current(
    listed: &[Listed],
    scale: f64,
    bundles: &mut HashMap<i32, Option<String>>,
) -> Current {
    // Each popup belongs over the frontmost normal window of its app
    // behind it, which is the one it opened from.
    let mut current = Current::new();
    let screen = Listed::screen();
    for (i, w) in listed.iter().enumerate() {
        let Some(kind) = kind_for_layer(w.layer) else {
            continue;
        };
        if w.width < 1.0 || w.height < 1.0 {
            continue;
        }
        if kind == WindowKind::Normal && (w.width < SMALLEST.0 || w.height < SMALLEST.1) {
            continue;
        }
        let bundle = bundles
            .entry(w.pid)
            .or_insert_with(|| apps::bundle_of(w.pid))
            .clone();
        let Some(app) = bundle else { continue };
        if FURNITURE.contains(&app.as_str()) {
            continue;
        }
        let parent = match kind {
            WindowKind::Normal | WindowKind::Fullscreen => None,
            WindowKind::Popup => {
                let behind = listed[i + 1..].iter().find(|o| {
                    o.pid == w.pid
                        && kind_for_layer(o.layer) == Some(WindowKind::Normal)
                        && o.width >= SMALLEST.0
                        && o.height >= SMALLEST.1
                });
                match behind {
                    Some(o) => Some(o.id),
                    // A panel with nothing of its app under it is a
                    // window in its own right.
                    None if w.layer < 100 => None,
                    None => continue,
                }
            }
        };
        // A sheet hangs from its window's title bar and is shown over
        // it the way a popup is. A window-alone capture of a sheet is of
        // the window it hangs from as well, squeezed into the sheet's
        // size, so a sheet is cut from the display as a popup is.
        let (kind, parent) = match (kind, parent) {
            (WindowKind::Popup, None) => (WindowKind::Normal, None),
            (WindowKind::Normal, _) => match sheet_of(w, &listed[i + 1..]) {
                Some(id) => (WindowKind::Popup, Some(id)),
                None if w.fills(screen) => (WindowKind::Fullscreen, None),
                None => (WindowKind::Normal, None),
            },
            other => other,
        };
        current.insert(
            w.id,
            (
                WindowInfo {
                    window: w.id,
                    app,
                    title: w.title.clone(),
                    x: w.x,
                    y: w.y,
                    width: w.width,
                    height: w.height,
                    scale,
                    kind,
                    parent,
                },
                w.pid,
            ),
        );
    }
    current
}

/// Tells watching clients what opened, changed or closed since the last look.
pub(super) fn tell(hub: &Hub, current: &Current) {
    let mut events = Vec::new();
    {
        let mut windows = hub.windows.lock().unwrap();
        windows.retain(|id, _| {
            let keep = current.contains_key(id);
            if !keep {
                events.push(Message::WindowClosed(WindowRef { window: *id }));
            }
            keep
        });
        for (id, (info, pid)) in current {
            match windows.get_mut(id) {
                Some(known) if known.info == *info => {}
                Some(known) => {
                    known.info = info.clone();
                    events.push(Message::WindowChanged(info.clone()));
                }
                None => {
                    windows.insert(
                        *id,
                        Tracked {
                            info: info.clone(),
                            pid: *pid,
                            keyframe: Arc::new(AtomicBool::new(true)),
                        },
                    );
                    events.push(Message::WindowOpened(info.clone()));
                }
            }
        }
    }
    for event in &events {
        hub.broadcast(event);
    }
}
