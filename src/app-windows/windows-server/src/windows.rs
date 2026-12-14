//! The windows on the guest's screen: which of them the host should see,
//! how big they are and where, and a stream of pictures for each while
//! someone watches. The list is read every 100 ms, as macOS's is.
//!
//! A window is a normal window of an app, or a popup (menu, tooltip, drop
//! down) shown over the normal window of the same app behind it, which is
//! the one it opened from.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use app_server_core::{Hub, Tracked};
use app_windows_protocol::{Message, Video, WindowInfo, WindowKind, WindowRef};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, GWL_STYLE, GW_OWNER,
    WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::apps;
use crate::capture::{Capture, Device};
use crate::convert::Crop;
use crate::encode::Encoder;

const TICK: Duration = Duration::from_millis(100);

/// Normal windows smaller than this are not worth a window of their own on
/// the host: the guest's own little helpers.
const SMALLEST: (f64, f64) = (40.0, 24.0);

/// Windows that are part of Windows' own screen, not apps.
const FURNITURE_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "Windows.UI.Core.CoreWindow",
];
const FURNITURE_PROGRAMS: &[&str] = &[
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "lockapp.exe",
    "textinputhost.exe",
];

/// A window as Windows lists it.
struct Listed {
    window: HWND,
    pid: u32,
    title: String,
    class: String,
    style: u32,
    ex_style: u32,
    owned: bool,
    /// What a person sees of it, in pixels.
    frame: RECT,
    dpi: u32,
}

pub fn id_of(window: HWND) -> u32 {
    window.0 as usize as u32
}

pub fn handle_of(id: u32) -> HWND {
    HWND(id as usize as *mut _)
}

fn list() -> Vec<Listed> {
    unsafe extern "system" fn each(window: HWND, into: LPARAM) -> BOOL {
        let into = &mut *(into.0 as *mut Vec<Listed>);
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 {
            return true.into();
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let mut title = [0u16; 512];
        let len = GetWindowTextW(window, &mut title).max(0) as usize;
        let mut class = [0u16; 256];
        let len_class = GetClassNameW(window, &mut class).max(0) as usize;
        let frame = frame_of(window);
        into.push(Listed {
            window,
            pid,
            title: String::from_utf16_lossy(&title[..len]),
            class: String::from_utf16_lossy(&class[..len_class]),
            style: GetWindowLongPtrW(window, GWL_STYLE) as u32,
            ex_style: GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
            owned: GetWindow(window, GW_OWNER).is_ok_and(|o| !o.0.is_null()),
            frame,
            dpi: GetDpiForWindow(window),
        });
        true.into()
    }
    let mut windows: Vec<Listed> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut windows as *mut _ as isize));
    }
    windows
}

/// What a person sees of a window: its rectangle less the invisible borders
/// Windows 10 and 11 give it to be resized by.
pub fn frame_of(window: HWND) -> RECT {
    unsafe {
        let mut frame = RECT::default();
        if DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut frame as *mut _ as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            return frame;
        }
        let _ = GetWindowRect(window, &mut frame);
        frame
    }
}

pub fn rect_of(window: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe {
        let _ = GetWindowRect(window, &mut rect);
    }
    rect
}

/// Whether this is a window the host should see as a popup.
fn is_popup(w: &Listed) -> bool {
    let caption = w.style & WS_CAPTION.0 == WS_CAPTION.0;
    w.class == "#32768"
        || (!caption
            && (w.ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0
                || (w.owned && w.style & WS_POPUP.0 != 0)))
}

fn is_normal_candidate(w: &Listed) -> bool {
    let caption = w.style & WS_CAPTION.0 == WS_CAPTION.0;
    if w.ex_style & WS_EX_TOOLWINDOW.0 != 0 && w.ex_style & WS_EX_APPWINDOW.0 == 0 && !caption {
        return false;
    }
    caption || !w.title.is_empty()
}

fn size_of(w: &Listed) -> (f64, f64) {
    let scale = f64::from(w.dpi.max(96)) / 96.0;
    (
        f64::from(w.frame.right - w.frame.left) / scale,
        f64::from(w.frame.bottom - w.frame.top) / scale,
    )
}

struct Stream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Stream {
    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The window thread: forever, the window list, its changes, the streams.
pub fn track(hub: &Arc<Hub>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let own = std::process::id();
    let mut streams: HashMap<u32, Stream> = HashMap::new();
    // Programs by process, which stay the same as long as the process does.
    let mut programs: HashMap<u32, Option<String>> = HashMap::new();
    // When a stream last failed, so a window it cannot capture is not
    // tried every tick.
    let mut failed: HashMap<u32, Instant> = HashMap::new();
    loop {
        thread::sleep(TICK);
        let listed = list();

        let mut current: BTreeMap<u32, (WindowInfo, u32)> = BTreeMap::new();
        for (i, w) in listed.iter().enumerate() {
            if w.pid == own || FURNITURE_CLASSES.contains(&w.class.as_str()) {
                continue;
            }
            let program = programs
                .entry(w.pid)
                .or_insert_with(|| apps::exe_of(w.pid).map(|p| p.to_lowercase()))
                .clone();
            if program.as_deref().is_some_and(|p| {
                FURNITURE_PROGRAMS
                    .iter()
                    .any(|f| p.ends_with(&format!("\\{f}")))
            }) {
                continue;
            }
            let (width, height) = size_of(w);
            if width < 1.0 || height < 1.0 {
                continue;
            }
            let (kind, parent) = if is_popup(w) {
                // Over the window of its app behind it.
                let behind = listed[i + 1..].iter().find(|o| {
                    o.pid == w.pid && !is_popup(o) && is_normal_candidate(o) && {
                        let (ow, oh) = size_of(o);
                        ow >= SMALLEST.0 && oh >= SMALLEST.1
                    }
                });
                match behind {
                    Some(o) => (WindowKind::Popup, Some(id_of(o.window))),
                    None => continue,
                }
            } else {
                if !is_normal_candidate(w) || width < SMALLEST.0 || height < SMALLEST.1 {
                    continue;
                }
                (WindowKind::Normal, None)
            };
            let Some(app) = apps::app_of(w.window, w.pid) else {
                continue;
            };
            let scale = f64::from(w.dpi.max(96)) / 96.0;
            current.insert(
                id_of(w.window),
                (
                    WindowInfo {
                        window: id_of(w.window),
                        app,
                        title: w.title.clone(),
                        x: f64::from(w.frame.left) / scale,
                        y: f64::from(w.frame.top) / scale,
                        width,
                        height,
                        scale,
                        kind,
                        parent,
                    },
                    w.pid,
                ),
            );
        }
        programs.retain(|pid, _| listed.iter().any(|w| w.pid == *pid));

        let watched = hub.watched();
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
            for (id, (info, pid)) in &current {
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
                                pid: *pid as i32,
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

        // Streams follow: none at all while nobody watches.
        streams.retain(|id, s| {
            let gone = !watched || !current.contains_key(id);
            let dead = s.thread.as_ref().is_some_and(JoinHandle::is_finished);
            if dead && !gone {
                failed.insert(*id, Instant::now());
            }
            if gone || dead {
                s.stop();
            }
            !(gone || dead)
        });
        failed.retain(|id, _| current.contains_key(id));
        if !watched {
            continue;
        }
        for id in current.keys() {
            if streams.contains_key(id)
                || failed
                    .get(id)
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(2))
            {
                continue;
            }
            let Some(tracked) = hub.window(*id) else {
                continue;
            };
            eprintln!(
                "window {id}: capturing {} \"{}\"",
                tracked.info.app, tracked.info.title
            );
            let stop = Arc::new(AtomicBool::new(false));
            let thread = {
                let (hub, stop, id) = (hub.clone(), stop.clone(), *id);
                thread::Builder::new()
                    .name(format!("window {id}"))
                    .spawn(move || {
                        if let Err(e) = stream(&hub, id, &tracked, &stop) {
                            eprintln!("window {id}: {e}");
                        }
                    })
                    .ok()
            };
            streams.insert(*id, Stream { stop, thread });
        }
    }
}

/// One window's pictures until told to stop or the window cannot be
/// captured any longer.
fn stream(
    hub: &Arc<Hub>,
    id: u32,
    tracked: &Tracked,
    stop: &AtomicBool,
) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
    }
    let window = handle_of(id);
    let mut capture = Capture::new(Device::new()?, window)?;
    let epoch = Instant::now();
    let mut encoder: Option<Encoder> = None;
    let mut nv12 = Vec::new();
    let mut last: Option<(Vec<u8>, u32, u32)> = None;
    let mut sent = false;
    while !stop.load(Ordering::Relaxed) {
        let got = capture.next(
            |content| {
                let outer = rect_of(window);
                let frame = frame_of(window);
                let (cw, ch) = (content.Width as i64, content.Height as i64);
                let whole = Crop {
                    x: 0,
                    y: 0,
                    width: cw.max(0) as usize,
                    height: ch.max(0) as usize,
                };
                // Pictures of a window have either its whole rectangle,
                // invisible borders and all, or only what shows.
                if (
                    i64::from(outer.right - outer.left),
                    i64::from(outer.bottom - outer.top),
                ) == (cw, ch)
                {
                    let x = (frame.left - outer.left).max(0) as usize;
                    let y = (frame.top - outer.top).max(0) as usize;
                    Some(Crop {
                        x,
                        y,
                        width: (frame.right - frame.left).max(0) as usize,
                        height: (frame.bottom - frame.top).max(0) as usize,
                    })
                } else {
                    Some(whole)
                }
            },
            &mut nv12,
        )?;
        let again = tracked.keyframe.load(Ordering::Relaxed);
        let (picture, width, height) = match (got, &last) {
            (Some((w, h)), _) => {
                last = Some((nv12.clone(), w, h));
                (&nv12, w, h)
            }
            // Nothing new on the window, but a viewer that just joined or
            // lost its place needs a picture to start from.
            (None, Some((old, w, h))) if again => (old, *w, *h),
            _ => {
                thread::sleep(Duration::from_millis(4));
                continue;
            }
        };
        if encoder
            .as_ref()
            .is_none_or(|e| (e.width, e.height) != (width, height))
        {
            encoder = Some(Encoder::new(width, height)?);
            tracked.keyframe.store(true, Ordering::Relaxed);
        }
        let encoder = encoder.as_mut().unwrap();
        if tracked.keyframe.swap(false, Ordering::Relaxed) {
            encoder.force_keyframe();
        }
        let micros = epoch.elapsed().as_micros() as u64;
        for out in encoder.encode(picture, micros)? {
            if !sent {
                sent = true;
                eprintln!(
                    "window {id}: first picture sent, {} bytes{}",
                    out.data.len(),
                    if out.keyframe { ", a keyframe" } else { "" }
                );
            }
            hub.video(
                Video {
                    window: id,
                    width,
                    height,
                    keyframe: out.keyframe,
                    micros,
                    data: out.data,
                },
                &tracked.keyframe,
            );
        }
    }
    Ok(())
}

/// The title of a window as Windows has it, for logs.
#[allow(dead_code)]
pub fn title_of(window: HWND) -> String {
    let mut title = [0u16; 512];
    let len = unsafe { GetWindowTextW(window, &mut title) }.max(0) as usize;
    String::from_utf16_lossy(&title[..len])
}
