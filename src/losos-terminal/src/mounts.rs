//! What the container has at `/`.

use std::fs::{File, create_dir_all, read_link, set_permissions, symlink_metadata};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};
use rustix::mount::{
    MountFlags, MountPropagationFlags, UnmountFlags, mount, mount_bind, mount_bind_recursive,
    mount_change, unmount,
};
use rustix::process::pivot_root;

use crate::home::Home;
use crate::person::Person;
use crate::place::{Folder, Place};

mod devices;

use devices::Device;

/// The new `/` while it is put together. The system's own files are the
/// computer's, which all belong to root, so nobody in here can change them.
#[derive(Debug)]
pub struct Mounts {
    root: PathBuf,
}

impl Mounts {
    pub fn begin(folder: &Folder) -> Result<Self> {
        let slave = MountPropagationFlags::DOWNSTREAM | MountPropagationFlags::REC;
        mount_change("/", slave)
            .into_diagnostic()
            .wrap_err("leaving the computer's mounts")?;
        let new = Self {
            root: folder.root(),
        };
        create_dir_all(&new.root).into_diagnostic()?;
        Self::memory(&new.root, "mode=0755")?;
        Ok(new)
    }

    /// The programs and settings of the system.
    pub fn system(&self) -> Result<()> {
        for folder in [
            "/nix/store",
            "/usr",
            "/bin",
            "/sbin",
            "/lib",
            "/lib64",
            "/etc",
        ] {
            let from = Path::new(folder);
            if from.is_symlink() {
                self.link(from)?;
            } else if from.is_dir() {
                self.folder(from, from)?;
            }
        }
        create_dir_all(self.at("/run")).into_diagnostic()?;
        for link in ["/run/current-system", "/run/opengl-driver"] {
            if Path::new(link).is_symlink() {
                self.link(Path::new(link))?;
            }
        }
        for folder in ["/tmp", "/var/tmp"] {
            create_dir_all(self.at(folder)).into_diagnostic()?;
            Self::memory(&self.at(folder), "mode=1777")?;
        }
        Ok(())
    }

    /// Its own processes and terminals, and none of the computer's devices.
    pub fn kernel(&self) -> Result<()> {
        let safe = MountFlags::NOSUID | MountFlags::NODEV | MountFlags::NOEXEC;
        for (kind, at, flags) in [
            ("proc", "/proc", safe),
            ("sysfs", "/sys", safe | MountFlags::RDONLY),
        ] {
            create_dir_all(self.at(at)).into_diagnostic()?;
            mount(kind, self.at(at), kind, flags, None)
                .into_diagnostic()
                .wrap_err_with(|| format!("mounting {at}"))?;
        }
        Device::mount(self)
    }

    /// The home folder, and the way out for the system's commands.
    pub fn person(&self, person: &Person, home: &Home, folder: &Folder) -> Result<()> {
        self.folder(&home.base(), home.theirs())?;
        for name in home.folders() {
            let shared = home.theirs().join(name);
            self.folder(&shared, &shared)?;
        }
        let runtime = self.at(person.runtime());
        create_dir_all(&runtime).into_diagnostic()?;
        set_permissions(&runtime, PermissionsExt::from_mode(0o700)).into_diagnostic()?;
        for folder in [Place::Commands, Place::Own] {
            create_dir_all(self.at(folder.path())).into_diagnostic()?;
        }
        self.file(&folder.door(), Path::new(Place::Door.path()))?;
        if folder.windows().exists() {
            self.file(&folder.windows(), Path::new(Place::Windows.path()))?;
        }
        self.folder(&folder.own(), Path::new(Place::Own.path()))?;
        // Where systemd-resolved would have the names of servers.
        let resolved = self.at("/run/systemd/resolve");
        create_dir_all(&resolved).into_diagnostic()?;
        for name in ["resolv.conf", "stub-resolv.conf"] {
            std::fs::copy(folder.own().join("resolv.conf"), resolved.join(name))
                .into_diagnostic()?;
        }
        Ok(())
    }

    /// Makes it `/`. Nothing leads back to the computer's.
    pub fn enter(self) -> Result<()> {
        std::env::set_current_dir(&self.root).into_diagnostic()?;
        pivot_root(".", ".")
            .into_diagnostic()
            .wrap_err("changing /")?;
        unmount(".", UnmountFlags::DETACH).into_diagnostic()?;
        std::env::set_current_dir("/").into_diagnostic()?;
        for name in ["passwd", "group", "resolv.conf"] {
            let at = Path::new("/etc").join(name);
            // Where it leads to, which is in the new `/` now.
            let Ok(at) = at.canonicalize() else {
                continue;
            };
            mount_bind(Path::new(Place::Own.path()).join(name), &at)
                .into_diagnostic()
                .wrap_err_with(|| format!("mounting {}", at.display()))?;
        }
        Ok(())
    }

    fn at(&self, path: impl AsRef<Path>) -> PathBuf {
        let path = path.as_ref();
        self.root.join(path.strip_prefix("/").unwrap_or(path))
    }

    fn memory(at: &Path, options: &str) -> Result<()> {
        let options = std::ffi::CString::new(options).into_diagnostic()?;
        let flags = MountFlags::NOSUID | MountFlags::NODEV;
        mount("tmpfs", at, "tmpfs", flags, options.as_c_str())
            .into_diagnostic()
            .wrap_err_with(|| format!("mounting {}", at.display()))
    }

    fn link(&self, link: &Path) -> Result<()> {
        let target = read_link(link).into_diagnostic()?;
        symlink(target, self.at(link))
            .into_diagnostic()
            .wrap_err_with(|| format!("linking {}", link.display()))
    }

    fn folder(&self, from: &Path, at: &Path) -> Result<()> {
        let to = self.at(at);
        create_dir_all(&to).into_diagnostic()?;
        mount_bind_recursive(from, &to)
            .into_diagnostic()
            .wrap_err_with(|| format!("mounting {}", from.display()))
    }

    fn file(&self, from: &Path, at: &Path) -> Result<()> {
        let to = self.at(at);
        if symlink_metadata(&to).is_err() {
            File::create(&to).into_diagnostic()?;
        }
        mount_bind(from, &to)
            .into_diagnostic()
            .wrap_err_with(|| format!("mounting {}", from.display()))
    }
}
