//! A view, the toplevel it is in and the frames it renders.

use std::ptr;

use crate::ffi::{
    g_bytes_get_data, g_object_ref, g_object_unref, gpointer, wpe_buffer_get_height,
    wpe_buffer_get_width, wpe_buffer_import_to_pixels, wpe_toplevel_resize,
    wpe_toplevel_scale_changed, wpe_toplevel_state_changed, wpe_view_compute_press_count,
    wpe_view_event, wpe_view_focus_in, wpe_view_focus_out, wpe_view_get_toplevel,
    wpe_view_set_visible, WPEBuffer, WPEToplevel, WPEView, WPE_TOPLEVEL_STATE_ACTIVE,
};

use super::object::{connect, object, ManuallyDrop, NonNull, PhantomData};
use super::{gbool, take_error, Event};

object!(
    /// A `WebKitWebView`'s rendering surface and input target.
    View(WPEView)
);

impl View {
    pub fn set_visible(&self, visible: bool) {
        unsafe { wpe_view_set_visible(self.as_ptr(), gbool(visible)) }
    }

    pub fn set_focused(&self, focused: bool) {
        unsafe {
            if focused {
                wpe_view_focus_in(self.as_ptr());
            } else {
                wpe_view_focus_out(self.as_ptr());
            }
        }
    }

    /// The toplevel the view is in, once WebKit has given it one.
    #[must_use]
    pub fn toplevel(&self) -> Option<Toplevel> {
        unsafe { Toplevel::borrowed(wpe_view_get_toplevel(self.as_ptr())) }
    }

    pub fn send(&self, event: &Event) {
        unsafe { wpe_view_event(self.as_ptr(), event.as_ptr()) }
    }

    /// How many clicks a press at `x`, `y` with `button` at `time` makes
    /// in a row: 1, 2 for a double click, and so on.
    #[must_use]
    pub fn press_count(&self, x: f64, y: f64, button: u32, time: u32) -> u32 {
        unsafe { wpe_view_compute_press_count(self.as_ptr(), x, y, button, time) }
    }

    /// `buffer-rendered`: a new frame.
    pub fn on_buffer_rendered<F: Fn(&View, &Buffer) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(&View, &Buffer)>(
            view: *mut WPEView,
            buffer: *mut WPEBuffer,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(&View::passing(view), &Buffer::passing(buffer)) }
        }
        self.connect("buffer-rendered", trampoline::<F> as *const (), f);
    }
}

object!(
    /// The headless toplevel a view is in: its size, scale and state.
    Toplevel(WPEToplevel)
);

impl Toplevel {
    pub fn resize(&self, width: i32, height: i32) {
        unsafe { wpe_toplevel_resize(self.as_ptr(), width, height) };
    }

    pub fn set_scale(&self, scale: f64) {
        unsafe { wpe_toplevel_scale_changed(self.as_ptr(), scale) }
    }

    /// Active (the keyboard's) or not.
    pub fn set_active(&self, active: bool) {
        let state = if active { WPE_TOPLEVEL_STATE_ACTIVE } else { 0 };
        unsafe { wpe_toplevel_state_changed(self.as_ptr(), state) }
    }
}

object!(
    /// A rendered frame.
    Buffer(WPEBuffer)
);

impl Buffer {
    #[must_use]
    pub fn width(&self) -> usize {
        usize::try_from(unsafe { wpe_buffer_get_width(self.as_ptr()) }).unwrap_or(0)
    }

    #[must_use]
    pub fn height(&self) -> usize {
        usize::try_from(unsafe { wpe_buffer_get_height(self.as_ptr()) }).unwrap_or(0)
    }

    /// The frame's pixels, ARGB8888 rows that may be padded; they belong
    /// to the buffer.
    ///
    /// # Errors
    /// WPE's message when the buffer's pixels cannot be read.
    pub fn pixels(&self) -> Result<&[u8], String> {
        unsafe {
            let mut error = ptr::null_mut();
            let bytes = wpe_buffer_import_to_pixels(self.as_ptr(), &raw mut error);
            if bytes.is_null() {
                return Err(take_error(error));
            }
            let mut len = 0;
            let data = g_bytes_get_data(bytes, &raw mut len).cast::<u8>();
            if data.is_null() {
                return Ok(&[]);
            }
            let len = usize::try_from(len).map_err(|error| error.to_string())?;
            Ok(std::slice::from_raw_parts(data, len))
        }
    }
}
