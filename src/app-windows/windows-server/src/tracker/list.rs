//! The windows Windows lists, and what kind of window each is.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, GWL_STYLE, GW_OWNER,
    WS_CAPTION, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

use super::Geometry;

/// A window as Windows lists it.
pub struct Listed {
    pub window: HWND,
    pub pid: u32,
    pub title: String,
    pub class: String,
    style: u32,
    ex_style: u32,
    owned: bool,
    /// What a person sees of it, in pixels.
    pub frame: RECT,
    pub dpi: u32,
}

impl Listed {
    /// Every visible window, front to back.
    pub fn all() -> Vec<Listed> {
        let mut windows: Vec<Listed> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(Self::each), LPARAM(&raw mut windows as isize));
        }
        windows
    }

    unsafe extern "system" fn each(window: HWND, into: LPARAM) -> BOOL {
        let into = &mut *(into.0 as *mut Vec<Listed>);
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return true.into();
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
        if cloaked != 0 {
            return true.into();
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        let mut title = [0u16; 512];
        let len = GetWindowTextW(window, &mut title).max(0) as usize;
        let mut class = [0u16; 256];
        let len_class = GetClassNameW(window, &mut class).max(0) as usize;
        into.push(Listed {
            window,
            pid,
            title: String::from_utf16_lossy(&title[..len]),
            class: String::from_utf16_lossy(&class[..len_class]),
            style: GetWindowLongPtrW(window, GWL_STYLE) as u32,
            ex_style: GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
            owned: GetWindow(window, GW_OWNER).is_ok_and(|o| !o.0.is_null()),
            frame: Geometry::frame_of(window),
            dpi: GetDpiForWindow(window),
        });
        true.into()
    }

    fn captioned(&self) -> bool {
        self.style & WS_CAPTION.0 == WS_CAPTION.0
    }

    /// Whether the host should see this as a popup.
    pub fn is_popup(&self) -> bool {
        self.class == "#32768"
            || (!self.captioned()
                && (self.ex_style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0
                    || (self.owned && self.style & WS_POPUP.0 != 0)))
    }

    /// Whether this could be a normal window of an app.
    pub fn is_normal_candidate(&self) -> bool {
        let helper = self.ex_style & WS_EX_TOOLWINDOW.0 != 0
            && self.ex_style & WS_EX_APPWINDOW.0 == 0
            && !self.captioned();
        !helper && (self.captioned() || !self.title.is_empty())
    }

    pub fn scale(&self) -> f64 {
        f64::from(self.dpi.max(96)) / 96.0
    }

    /// Its size in the points the host uses.
    pub fn size(&self) -> (f64, f64) {
        let scale = self.scale();
        (
            f64::from(self.frame.right - self.frame.left) / scale,
            f64::from(self.frame.bottom - self.frame.top) / scale,
        )
    }

    /// Normal windows smaller than this are not worth a window of their own
    /// on the host: the guest's own little helpers.
    pub fn big_enough(&self) -> bool {
        let (width, height) = self.size();
        width >= 40.0 && height >= 24.0
    }

    /// Windows that are part of Windows' own screen, not apps.
    pub fn is_furniture(&self) -> bool {
        matches!(
            self.class.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "XamlExplorerHostIslandWindow"
                | "Windows.UI.Core.CoreWindow"
        )
    }

    /// Whether a program (lower case path) is part of Windows' own screen.
    pub fn is_furniture_program(program: &str) -> bool {
        [
            "startmenuexperiencehost.exe",
            "searchhost.exe",
            "shellexperiencehost.exe",
            "lockapp.exe",
            "textinputhost.exe",
        ]
        .iter()
        .any(|f| program.ends_with(&format!("\\{f}")))
    }
}
