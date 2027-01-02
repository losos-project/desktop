//! The windows UI Automation lists, and what kind of window each is.

use uiautomation::core::UIElement;
use uiautomation::types::ControlType;

use crate::uia::Desktop;

/// A top-level window as Windows lists it.
pub struct Listed {
    /// The window's number: what the host and Windows both call it.
    pub id: u32,
    pub pid: u32,
    pub title: String,
    class: String,
    control: ControlType,
    offscreen: bool,
    /// What a person sees of it, in pixels.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Listed {
    /// Every window, front to back.
    ///
    /// # Errors
    ///
    /// When the desktop cannot be read.
    pub fn all(desktop: &Desktop) -> Result<Vec<Listed>, String> {
        Ok(desktop.top_level()?.iter().filter_map(Self::of).collect())
    }

    fn of(element: &UIElement) -> Option<Listed> {
        let handle: isize = element.get_cached_native_window_handle().ok()?.into();
        let rect = element.get_cached_bounding_rectangle().ok()?;
        Some(Listed {
            id: u32::try_from(handle).ok()?,
            pid: element.get_cached_process_id().ok()?.try_into().ok()?,
            title: element.get_cached_name().unwrap_or_default(),
            class: element.get_cached_classname().unwrap_or_default(),
            control: element.get_cached_control_type().ok()?,
            offscreen: element.is_cached_offscreen().unwrap_or(false),
            x: rect.get_left(),
            y: rect.get_top(),
            width: rect.get_right() - rect.get_left(),
            height: rect.get_bottom() - rect.get_top(),
        })
    }

    /// Whether the host should see this as a popup: a menu or a tooltip.
    pub fn is_popup(&self) -> bool {
        self.class == "#32768"
            || self.class.starts_with("tooltips_class")
            || matches!(self.control, ControlType::Menu | ControlType::ToolTip)
    }

    /// Whether this could be a normal window of an app.
    pub fn is_normal_candidate(&self) -> bool {
        self.control == ControlType::Window && !self.title.is_empty() && !self.offscreen
    }

    /// Whether this is the desktop behind the icons, as large as the screen.
    pub fn is_desktop(&self) -> bool {
        self.class == "Progman"
    }

    /// Whether this covers the whole screen, which `desktop` does, and no
    /// more. A maximized window leaves the taskbar free, or is a border
    /// larger.
    pub fn fills(&self, desktop: &Self) -> bool {
        let place = |w: &Self| (w.x, w.y, w.width, w.height);
        place(self) == place(desktop)
    }

    /// Normal windows smaller than this are not worth a window of their own
    /// on the host: the guest's own little helpers.
    pub fn big_enough(&self) -> bool {
        self.width >= 40 && self.height >= 24
    }

    /// Whether the host should ignore this window: ours, empty, or furniture.
    #[must_use]
    pub fn hidden_from(&self, own: crate::filter::Server) -> bool {
        own.hides(
            self.id,
            self.pid,
            &self.class,
            &self.title,
            self.width,
            self.height,
        )
    }

    /// Whether a program (lower case name) is part of Windows' own screen.
    pub fn is_furniture_program(program: &str) -> bool {
        crate::filter::is_furniture_program(program)
    }
}
