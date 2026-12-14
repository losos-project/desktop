//! Reading back what was typed, from the window itself.

use uiautomation::core::UIElement;
use uiautomation::patterns::UITextPattern;

use crate::uia::Desktop;

/// The text a window shows, as UI Automation reads it.
pub struct Readback;

impl Readback {
    /// The text of the first part of the window that holds text.
    ///
    /// # Errors
    ///
    /// When the window has no such part or it will not be read.
    pub fn of(window: u32) -> Result<String, String> {
        let desktop = Desktop::new()?;
        let editor = desktop
            .automation()
            .create_matcher()
            .from(desktop.window(window)?)
            .depth(12)
            .timeout(2000)
            .filter_fn(Box::new(|e: &UIElement| {
                Ok(e.get_pattern::<UITextPattern>().is_ok())
            }))
            .find_first()
            .map_err(|e| format!("window {window} has no text: {e}"))?;
        editor
            .get_pattern::<UITextPattern>()
            .and_then(|text| text.get_document_range())
            .and_then(|range| range.get_text(-1))
            .map_err(|e| format!("reading window {window}: {e}"))
    }
}
