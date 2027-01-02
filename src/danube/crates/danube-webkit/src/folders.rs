//! The person's folders, as their desktop names them.

use std::path::PathBuf;

use crate::ffi::{g_get_user_special_dir, G_USER_DIRECTORY_DOWNLOAD};

use super::string;

/// The folders that `user-dirs.dirs` names, in the person's language.
pub struct Folders;

impl Folders {
    /// Where downloads go, when the desktop says. A Flatpak has that folder
    /// under its own name, and what it writes beside it is lost.
    #[must_use]
    pub fn downloads() -> Option<PathBuf> {
        unsafe { string(g_get_user_special_dir(G_USER_DIRECTORY_DOWNLOAD)) }.map(PathBuf::from)
    }
}
