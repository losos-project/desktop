//! The web context: the schemes Danube serves in it, its security manager, and
//! what it is told before its first web process starts.

use std::path::{Path, PathBuf};

use crate::ffi::{
    g_object_ref, g_object_unref, gpointer,
    webkit_security_manager_register_uri_scheme_as_cors_enabled,
    webkit_security_manager_register_uri_scheme_as_secure, webkit_web_context_add_path_to_sandbox,
    webkit_web_context_get_default, webkit_web_context_get_security_manager,
    webkit_web_context_register_uri_scheme,
    webkit_web_context_set_web_process_extensions_directory, WebKitSecurityManager,
    WebKitURISchemeRequest, WebKitWebContext,
};

use super::object::{connect, never_null, object, ManuallyDrop, NonNull, PhantomData};
use super::{cpath, cstring, gbool, URISchemeRequest};

object!(
    /// The web context every view shares: its URI schemes, its security
    /// policy and the web process extension it loads.
    WebContext(WebKitWebContext)
);

impl WebContext {
    #[must_use]
    pub fn global() -> Self {
        never_null(unsafe { Self::borrowed(webkit_web_context_get_default()) })
    }

    #[must_use]
    pub fn security_manager(&self) -> SecurityManager {
        never_null(unsafe {
            SecurityManager::borrowed(webkit_web_context_get_security_manager(self.as_ptr()))
        })
    }

    /// Serves `scheme` from `f`, which answers each request with
    /// [`URISchemeRequest::finish`] or [`URISchemeRequest::finish_error`].
    pub fn register_uri_scheme<F: Fn(URISchemeRequest) + 'static>(&self, scheme: &str, f: F) {
        unsafe extern "C" fn trampoline<F: Fn(URISchemeRequest)>(
            request: *mut WebKitURISchemeRequest,
            data: gpointer,
        ) {
            let request =
                unsafe { URISchemeRequest::borrowed(request) }.expect("WebKit never passes NULL");
            unsafe { (*(data as *const F))(request) }
        }
        unsafe extern "C" fn free<F>(data: gpointer) {
            drop(unsafe { Box::from_raw(data.cast::<F>()) });
        }
        let scheme = cstring(scheme);
        let data = Box::into_raw(Box::new(f)) as gpointer;
        unsafe {
            webkit_web_context_register_uri_scheme(
                self.as_ptr(),
                scheme.as_ptr(),
                Some(trampoline::<F>),
                data,
                Some(free::<F>),
            );
        }
    }

    /// Lets every web process see `path`, read-only or not. Only before
    /// the first one starts.
    pub fn add_path_to_sandbox(&self, path: &Path, read_only: bool) {
        let path = cpath(path);
        unsafe {
            webkit_web_context_add_path_to_sandbox(self.as_ptr(), path.as_ptr(), gbool(read_only));
        }
    }

    /// Has every web process load the web process extensions in `dir`.
    /// Only before the first one starts.
    pub fn set_extensions_directory(&self, dir: &Path) {
        let dir = cpath(dir);
        unsafe {
            webkit_web_context_set_web_process_extensions_directory(self.as_ptr(), dir.as_ptr());
        }
    }

    /// Shows the web processes the files a page is given to upload: the
    /// document portal's, where only the files the person chose are.
    pub fn share_documents(&self) {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        if let Some(doc) = runtime
            .map(|dir| dir.join("doc"))
            .filter(|doc| doc.is_dir())
        {
            self.add_path_to_sandbox(&doc, true);
        }
    }
}

object!(
    /// How the context treats URI schemes it does not know.
    SecurityManager(WebKitSecurityManager)
);

impl SecurityManager {
    /// Pages of `scheme` count as secure contexts, as https does.
    pub fn register_uri_scheme_as_secure(&self, scheme: &str) {
        let scheme = cstring(scheme);
        unsafe {
            webkit_security_manager_register_uri_scheme_as_secure(self.as_ptr(), scheme.as_ptr());
        }
    }

    /// Other origins may fetch from `scheme` when its responses allow it.
    pub fn register_uri_scheme_as_cors_enabled(&self, scheme: &str) {
        let scheme = cstring(scheme);
        unsafe {
            webkit_security_manager_register_uri_scheme_as_cors_enabled(
                self.as_ptr(),
                scheme.as_ptr(),
            );
        }
    }
}
