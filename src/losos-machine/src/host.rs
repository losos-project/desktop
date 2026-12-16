//! What the host has that a machine's definition depends on.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use crate::System;

/// The host, as far as machines care.
pub struct Host;

impl Host {
    /// Whether the host has KVM for a hypervisor to use.
    ///
    /// Whether the device exists, not whether this process can open it: the
    /// hypervisor that runs the machines runs as someone else.
    #[must_use]
    pub fn has_kvm() -> bool {
        Path::new("/dev/kvm").exists()
    }

    /// The host's architecture, as Rust spells it.
    #[must_use]
    pub fn arch() -> String {
        env::consts::ARCH.to_owned()
    }

    /// The first render node under `dri`, by name, so the same GPU each time.
    #[must_use]
    pub fn first_render_node(dri: &Path) -> Option<String> {
        let mut nodes: Vec<PathBuf> = fs::read_dir(dri)
            .ok()?
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
            .map(|entry| entry.path())
            .collect();
        nodes.sort();
        nodes.first().map(|node| node.display().to_string())
    }

    /// Where a host's packages put the CD of tools for `system`, under one of
    /// the XDG data directories.
    #[must_use]
    pub fn tools_path(system: System) -> String {
        format!("losos/machines/{}-tools.iso", system.name())
    }

    /// The first CD of tools for `system` under `$XDG_DATA_DIRS`, or under the
    /// specification's own default directories when that is unset.
    #[must_use]
    pub fn tools(system: System) -> Option<PathBuf> {
        let dirs = env::var_os("XDG_DATA_DIRS")
            .filter(|dirs| !dirs.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let path = Self::tools_path(system);
        env::split_paths(&dirs)
            .map(|dir| dir.join(&path))
            .find(|cd| cd.is_file())
    }
}
