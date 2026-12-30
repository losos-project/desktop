//! This PC's graphics card, as a virtual one the machine has a driver for:
//! its OpenGL and Vulkan are run here by virglrenderer.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use app_support_common::tool::Tool;

use crate::system::System;

/// A card's device for programs that only draw.
pub struct Card(PathBuf);

impl Card {
    /// The first one, unless the person switched it off for the system.
    pub fn of(system: System) -> Option<Self> {
        Tool::new("losos-draws-with-card", [system.app()])
            .run()
            .ok()?;
        Self::first(Path::new("/dev/dri"))
    }

    fn first(folder: &Path) -> Option<Self> {
        let nodes = fs::read_dir(folder).ok()?.flatten();
        nodes
            .filter(|node| node.file_name().to_string_lossy().starts_with("renderD"))
            .map(|node| node.path())
            .min()
            .map(Self)
    }

    pub fn arguments(&self) -> [String; 4] {
        [
            "-device".to_owned(),
            "virtio-gpu-gl-pci,venus=on,blob=on,hostmem=1G,addr=0x12".to_owned(),
            "-display".to_owned(),
            format!("egl-headless,rendernode={}", self.0.display()),
        ]
    }

    /// Where the Vulkan that virglrenderer loads by name is
    /// (nixos/pkgs/linux-systems).
    pub fn libraries() -> OsString {
        std::env::var_os("LINUX_SYSTEMS_VULKAN").unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
