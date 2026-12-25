//! Finding text in a page.

use crate::ffi::{
    g_object_ref, g_object_unref, gpointer, guint, webkit_find_controller_search,
    webkit_find_controller_search_finish, webkit_find_controller_search_next,
    webkit_find_controller_search_previous, WebKitFindController,
    WEBKIT_FIND_OPTIONS_CASE_INSENSITIVE, WEBKIT_FIND_OPTIONS_WRAP_AROUND,
};

use super::cstring;
use super::object::{connect, object, ManuallyDrop, NonNull, PhantomData};

object!(
    /// Finding text in a page: one search at a time, highlighted in it.
    FindController(WebKitFindController)
);

/// The most matches a search counts and highlights.
const MATCHES: u32 = 1000;

impl FindController {
    /// Highlights every match of `text`, case-insensitively, wrapping round
    /// the page, and goes to the first; `found-text` or
    /// `failed-to-find-text` says how it went.
    pub fn search(&self, text: &str) {
        let text = cstring(text);
        let options = WEBKIT_FIND_OPTIONS_CASE_INSENSITIVE | WEBKIT_FIND_OPTIONS_WRAP_AROUND;
        unsafe { webkit_find_controller_search(self.as_ptr(), text.as_ptr(), options, MATCHES) }
    }

    pub fn next(&self) {
        unsafe { webkit_find_controller_search_next(self.as_ptr()) }
    }

    pub fn previous(&self) {
        unsafe { webkit_find_controller_search_previous(self.as_ptr()) }
    }

    /// Ends the search and takes the highlights away.
    pub fn finish(&self) {
        unsafe { webkit_find_controller_search_finish(self.as_ptr()) }
    }

    /// `found-text`, with how many matches there are.
    pub fn on_found<F: Fn(u32) + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(u32)>(
            _: *mut WebKitFindController,
            count: guint,
            data: gpointer,
        ) {
            unsafe { (*(data as *const F))(count) }
        }
        self.connect("found-text", trampoline::<F> as *const (), f);
    }

    /// `failed-to-find-text`.
    pub fn on_not_found<F: Fn() + 'static>(&self, f: F) {
        unsafe extern "C" fn trampoline<F: Fn()>(_: *mut WebKitFindController, data: gpointer) {
            unsafe { (*(data as *const F))() }
        }
        self.connect("failed-to-find-text", trampoline::<F> as *const (), f);
    }
}
