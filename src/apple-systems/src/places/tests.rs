//! Folders for the other tests.

use super::*;

impl Places {
    pub fn under(folder: &Path) -> Self {
        Self {
            state: folder.join("state"),
            data: folder.join("data"),
            runtime: folder.join("runtime"),
        }
    }
}
