use super::*;

impl Places {
    /// Everything below one folder, for a test.
    pub fn within(folder: &Path) -> Self {
        Self {
            home: folder.join("home"),
            runtime: folder.join("run"),
            data: vec![folder.join("home/.local/share"), folder.join("share")],
            config: vec![folder.join("home/.config"), folder.join("etc")],
        }
    }
}
