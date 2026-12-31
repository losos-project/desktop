//! Where a system keeps its files, all in the person's home.

use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt as _, symlink},
    path::{Path, PathBuf},
};

use crate::system::System;

/// A system's folders.
pub struct Places {
    state: PathBuf,
    data: PathBuf,
    runtime: PathBuf,
}

impl Places {
    pub fn of(system: System) -> Self {
        let base =
            |variable: &str, fallback: &str| Self::base(variable, fallback).join(system.command());
        Self {
            state: base("XDG_STATE_HOME", ".local/state"),
            data: base("XDG_DATA_HOME", ".local/share"),
            runtime: base("XDG_RUNTIME_DIR", ".cache"),
        }
    }

    fn base(variable: &str, fallback: &str) -> PathBuf {
        std::env::var_os(variable)
            .filter(|value| !value.is_empty())
            .map_or_else(
                || PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback),
                PathBuf::from,
            )
    }

    /// Makes the folders, for nobody else to look into.
    pub fn make(&self) -> io::Result<()> {
        [&self.state, &self.data, &self.runtime]
            .into_iter()
            .try_for_each(|folder| {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(folder)
            })
    }

    pub fn data(&self) -> &Path {
        &self.data
    }

    /// The image as it was downloaded, kept until the system is set up.
    pub fn download(&self) -> PathBuf {
        self.data.join("download.qcow2")
    }

    pub fn downloaded(&self) -> u64 {
        self.download().metadata().map_or(0, |file| file.len())
    }

    /// The machine's disk.
    pub fn disk(&self) -> PathBuf {
        self.data.join("disk.qcow2")
    }

    /// Says that the setup is over, beside the disk it is about.
    pub fn ready(&self) -> PathBuf {
        self.data.join("ready")
    }

    pub fn is_set_up(&self) -> bool {
        self.ready().exists() && self.disk().exists()
    }

    /// Where the running machine's sockets are.
    pub fn runtime(&self) -> &Path {
        &self.runtime
    }

    /// Leads what the machine sends to `port` to the sound server for apps,
    /// which is not the person's own (docs/app-machines.md).
    pub fn give_sound(port: &Path) -> io::Result<()> {
        let _ = fs::remove_file(port);
        let server = Self::base("XDG_RUNTIME_DIR", ".cache").join("losos-app-machine/sound");
        symlink(server, port)
    }

    /// Why the last setup failed.
    pub fn problem(&self) -> Option<String> {
        let why = fs::read_to_string(self.state.join("problem")).ok()?;
        (!why.is_empty()).then_some(why)
    }

    /// Keeps why a setup failed for `status`, or forgets it.
    pub fn give_up(&self, why: &str) {
        // The setup's own end says as much.
        let _ = fs::write(self.state.join("problem"), why);
    }
}
