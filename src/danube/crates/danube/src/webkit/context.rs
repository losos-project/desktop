//! What the web context is told before its first web process starts.

use std::path::{Path, PathBuf};

use super::*;

impl WebContext {
    /// Lets every web process see `path`, read-only or not. Only before
    /// the first one starts.
    pub fn add_path_to_sandbox(&self, path: &Path, read_only: bool) {
        let path = cpath(path);
        unsafe {
            webkit_web_context_add_path_to_sandbox(self.as_ptr(), path.as_ptr(), gbool(read_only))
        }
    }

    /// Has every web process load the web process extensions in `dir`.
    /// Only before the first one starts.
    pub fn set_extensions_directory(&self, dir: &Path) {
        let dir = cpath(dir);
        unsafe {
            webkit_web_context_set_web_process_extensions_directory(self.as_ptr(), dir.as_ptr())
        }
    }

    /// Shows the web processes the files a page is given to upload: the
    /// document portal's (portal.rs), where only the files the person
    /// chose are.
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
