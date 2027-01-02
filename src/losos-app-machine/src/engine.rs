//! The engine an app runs on, if it is one that LosOS treats apart.

use std::path::{Path, PathBuf};

/// It is known by what an app ships, never by the app's name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Engine {
    Java,
    /// Chromium's, as Electron has it.
    Chromium,
    /// Firefox's, which is in this folder.
    Firefox(PathBuf),
}

impl Engine {
    /// The first there is anywhere in `folder`.
    pub fn of(folder: &Path) -> Option<Self> {
        let mut folders = vec![folder.to_owned()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                match entry.file_name().to_str() {
                    Some("libjvm.so") => return Some(Self::Java),
                    Some("libxul.so") => return Some(Self::Firefox(folder)),
                    // Qt's WebEngine has them too, and can do without.
                    Some("v8_context_snapshot.bin" | "snapshot_blob.bin")
                        if !folder.join("qtwebengine_resources.pak").exists() =>
                    {
                        return Some(Self::Chromium);
                    }
                    _ if entry.file_type().is_ok_and(|kind| kind.is_dir()) => {
                        folders.push(entry.path());
                    }
                    _ => {}
                }
            }
        }
        None
    }
}
