//! What the host asks of a window: raise, resize, close.

use app_server_core::Tracked;
use uiautomation::patterns::{UITransformPattern, UIWindowPattern};

use crate::uia::Desktop;

/// Window management, through UI Automation.
pub struct Windows;

impl Windows {
    /// Brings a window to the front and gives it the keyboard.
    ///
    /// # Errors
    ///
    /// When Windows will not.
    pub fn raise(window: u32) -> Result<(), String> {
        Desktop::new()?
            .window(window)?
            .set_focus()
            .map_err(|e| format!("raising window {window}: {e}"))
    }

    /// Resizes a window to `width` by `height`.
    ///
    /// # Errors
    ///
    /// When the window cannot be resized.
    pub fn resize(window: &Tracked, width: f64, height: f64) -> Result<(), String> {
        let id = window.info.window;
        Desktop::new()?
            .window(id)?
            .get_pattern::<UITransformPattern>()
            .and_then(|pattern| pattern.resize(width.round(), height.round()))
            .map_err(|e| format!("resizing window {id}: {e}"))
    }

    /// Asks a window to close, as its close button does.
    ///
    /// # Errors
    ///
    /// When the window cannot be closed.
    pub fn close(window: u32) -> Result<(), String> {
        Desktop::new()?
            .window(window)?
            .get_pattern::<UIWindowPattern>()
            .and_then(|pattern| pattern.close())
            .map_err(|e| format!("closing window {window}: {e}"))
    }
}
