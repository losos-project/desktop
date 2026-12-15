//! UI Automation, Windows' own way for one program to look at and drive the
//! windows of another, which is how this server lists, raises, resizes and
//! closes windows and reads their menus. The crate wraps it in safe Rust.

use uiautomation::core::{UIAutomation, UICacheRequest, UIElement};
use uiautomation::types::{Handle, TreeScope, UIProperty};

/// The guest's desktop as UI Automation sees it. COM objects belong to
/// the thread that made them, so each thread makes its own.
pub struct Desktop {
    automation: UIAutomation,
    cache: UICacheRequest,
}

impl Desktop {
    /// Connects to UI Automation.
    ///
    /// # Errors
    ///
    /// When Windows will not start it.
    pub fn new() -> Result<Self, String> {
        let automation = UIAutomation::new().map_err(|e| format!("UI Automation: {e}"))?;
        let cache = automation
            .create_cache_request()
            .map_err(|e| format!("UI Automation: {e}"))?;
        for property in [
            UIProperty::Name,
            UIProperty::ClassName,
            UIProperty::ProcessId,
            UIProperty::ControlType,
            UIProperty::BoundingRectangle,
            UIProperty::IsOffscreen,
            UIProperty::NativeWindowHandle,
        ] {
            cache
                .add_property(property)
                .map_err(|e| format!("UI Automation: {e}"))?;
        }
        Ok(Desktop { automation, cache })
    }

    /// Every top-level window, front to back, fetched in one go.
    ///
    /// # Errors
    ///
    /// When the desktop cannot be read.
    pub fn top_level(&self) -> Result<Vec<UIElement>, String> {
        let root = self
            .automation
            .get_root_element()
            .map_err(|e| e.to_string())?;
        let all = self
            .automation
            .create_true_condition()
            .map_err(|e| e.to_string())?;
        root.find_all_build_cache(TreeScope::Children, &all, &self.cache)
            .map_err(|e| e.to_string())
    }

    /// The window with this number, as the host knows it.
    ///
    /// # Errors
    ///
    /// When there is no such window.
    pub fn window(&self, id: u32) -> Result<UIElement, String> {
        let handle = Handle::from(isize::try_from(id).map_err(|e| e.to_string())?);
        self.automation
            .element_from_handle(handle)
            .map_err(|e| format!("window {id}: {e}"))
    }

    pub fn automation(&self) -> &UIAutomation {
        &self.automation
    }
}
