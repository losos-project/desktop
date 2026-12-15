//! The guest's clipboard.

/// The text on the clipboard, and how often it changed.
pub struct Clipboard;

impl Clipboard {
    /// The change count, and the text if there is some.
    pub fn get() -> (u64, Option<String>) {
        let count = clipboard_win::seq_num().map_or(0, |n| u64::from(n.get()));
        // Another program may have it open for a moment.
        let text = (0..5).find_map(|_| {
            clipboard_win::get_clipboard_string().ok().or_else(|| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                None
            })
        });
        (count, text)
    }

    pub fn set(text: &str) {
        let _ = clipboard_win::set_clipboard_string(text);
    }
}
