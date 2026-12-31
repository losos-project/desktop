//! `/dev` in the container.

use std::fs::create_dir_all;
use std::os::unix::fs::symlink;
use std::path::Path;

use miette::{Context, IntoDiagnostic, Result};
use rustix::mount::{MountFlags, mount};

use super::Mounts;

/// What of `/dev` every program expects.
#[derive(Clone, Copy)]
pub struct Device(&'static str);

impl Device {
    const fn all() -> [Self; 6] {
        [
            Self("null"),
            Self("zero"),
            Self("full"),
            Self("random"),
            Self("urandom"),
            Self("tty"),
        ]
    }

    const fn links() -> [(&'static str, &'static str); 5] {
        [
            ("ptmx", "pts/ptmx"),
            ("fd", "/proc/self/fd"),
            ("stdin", "/proc/self/fd/0"),
            ("stdout", "/proc/self/fd/1"),
            ("stderr", "/proc/self/fd/2"),
        ]
    }

    pub fn mount(at: &Mounts) -> Result<()> {
        for folder in ["/dev/pts", "/dev/shm"] {
            create_dir_all(at.at(folder)).into_diagnostic()?;
        }
        Mounts::memory(&at.at("/dev/shm"), "mode=1777")?;
        for Self(name) in Self::all() {
            let device = Path::new("/dev").join(name);
            at.file(&device, &device)?;
        }
        for (name, target) in Self::links() {
            symlink(target, at.at("/dev").join(name)).into_diagnostic()?;
        }
        let flags = MountFlags::NOSUID | MountFlags::NOEXEC;
        let options = Some(c"newinstance,ptmxmode=0666,mode=0620");
        mount("devpts", at.at("/dev/pts"), "devpts", flags, options)
            .into_diagnostic()
            .wrap_err("mounting /dev/pts")
    }
}
