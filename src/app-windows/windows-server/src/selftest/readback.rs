//! Reading back what was typed, from the window itself.

use uiautomation::core::UIElement;
use uiautomation::patterns::UITextPattern;

use crate::uia::Desktop;

/// The text a window shows, as UI Automation reads it.
pub struct Readback;

impl Readback {
    /// Everything the window shows as text: its editors' contents and the
    /// names of its parts, one per line.
    ///
    /// # Errors
    ///
    /// When the window's parts cannot be listed.
    pub fn of(window: u32) -> Result<String, String> {
        let desktop = Desktop::new()?;
        let parts = desktop
            .automation()
            .create_matcher()
            .from(desktop.window(window)?)
            .depth(12)
            .timeout(2000)
            .find_all()
            .map_err(|e| format!("window {window} has no parts: {e}"))?;
        Ok(parts.iter().map(Self::shown).collect::<Vec<_>>().join("\n"))
    }

    /// One part: its text if it holds some, else its name.
    fn shown(part: &UIElement) -> String {
        part.get_pattern::<UITextPattern>()
            .and_then(|text| text.get_document_range())
            .and_then(|range| range.get_text(-1))
            .or_else(|_| part.get_name())
            .unwrap_or_default()
    }
}
