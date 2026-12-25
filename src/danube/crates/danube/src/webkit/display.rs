//! The headless display, its keymap and its clipboard.

use std::ptr;

use crate::ffi::*;

use super::object::*;
use super::{cstring, string, take_error, FALSE};

object!(
    /// WPE's headless display: views render to buffers, not a screen.
    Display(WPEDisplay)
);

impl Display {
    /// A connected headless display, made the primary one.
    pub fn headless() -> Result<Self, String> {
        unsafe {
            let display = Self::owned(wpe_display_headless_new()).expect("WPE allocates or aborts");
            let mut error = ptr::null_mut();
            if wpe_display_connect(display.as_ptr(), &mut error) == FALSE {
                return Err(take_error(error));
            }
            wpe_display_set_primary(display.as_ptr());
            Ok(display)
        }
    }

    pub fn clipboard(&self) -> Clipboard {
        unsafe { Clipboard::borrowed(wpe_display_get_clipboard(self.as_ptr())) }
            .expect("a display has a clipboard")
    }

    /// The hardware keycode the keymap has for `keyval`, which pages see
    /// as `KeyboardEvent.code`; 0 when it has none.
    pub fn keycode(&self, keyval: u32) -> u32 {
        unsafe {
            let keymap = wpe_display_get_keymap(self.as_ptr());
            if keymap.is_null() {
                return 0;
            }
            let mut entries = ptr::null_mut();
            let mut n = 0;
            // A TRUE return fills `entries` with `n` of them.
            if wpe_keymap_get_entries_for_keyval(keymap, keyval, &mut entries, &mut n) == FALSE
                || n == 0
            {
                return 0;
            }
            // `as_ref` is `None` for a keymap that says TRUE and hands back
            // no array, so the read never touches a null pointer.
            let code = entries.as_ref().map_or(0, |entry| entry.keycode);
            g_free(entries.cast());
            code
        }
    }
}

object!(
    /// The display's clipboard, which pages copy to and paste from.
    Clipboard(WPEClipboard)
);

impl Clipboard {
    pub fn set_text(&self, text: &str) {
        unsafe {
            let content = wpe_clipboard_content_new();
            let text = cstring(text);
            wpe_clipboard_content_set_text(content, text.as_ptr());
            wpe_clipboard_set_content(self.as_ptr(), content);
            wpe_clipboard_content_unref(content);
        }
    }

    /// The text on it, when it holds any that is not a page's own.
    pub fn text(&self) -> Option<String> {
        unsafe {
            let content = wpe_clipboard_get_content(self.as_ptr());
            if content.is_null() {
                return None;
            }
            string(wpe_clipboard_content_get_text(content))
        }
    }

    /// `notify::change-count`: something was put on the clipboard.
    pub fn on_change<F: Fn(&Clipboard) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&Clipboard)>(
            clipboard: *mut WPEClipboard,
            _: *mut GParamSpec,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&Clipboard::passing(clipboard)) }
        }
        self.connect("notify::change-count", trampoline::<F> as *const (), f);
    }
}
