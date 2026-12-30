//! The computer's graphics card, for an app that asks for it.

use std::ffi::OsString;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

/// The kernel's drivers whose cards a machine can draw on. NVIDIA's own
/// cannot pass a machine what it draws, and a card without 3D has nothing
/// to give.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Driver {
    Amd,
    Intel,
    Nouveau,
}

impl Driver {
    fn named(name: &str) -> Option<Self> {
        match name {
            "amdgpu" => Some(Self::Amd),
            "i915" | "xe" => Some(Self::Intel),
            "nouveau" => Some(Self::Nouveau),
            _ => None,
        }
    }

    /// What Mesa calls its Vulkan drivers for these cards.
    const fn files(self) -> &'static [&'static str] {
        match self {
            Self::Amd => &["radeon_icd.x86_64.json"],
            Self::Intel => &["intel_icd.x86_64.json", "intel_hasvk_icd.x86_64.json"],
            Self::Nouveau => &["nouveau_icd.x86_64.json"],
        }
    }
}

/// How virglrenderer passes on what a machine draws, as it numbers it.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Passing {
    /// It waits for the card in threads of its own, and says when it is done.
    WaitsAside = 1 << 1,
    /// Vulkan, which OpenGL is drawn with too.
    Vulkan = 1 << 6,
    /// Not OpenGL, whose shaders it would have to translate itself.
    NoOpenGl = 1 << 7,
    AnswersAside = 1 << 8,
    /// By a program of its own, apart from the machine's memory and KVM.
    OwnProgram = 1 << 9,
}

impl Passing {
    fn flags() -> u32 {
        [
            Self::WaitsAside,
            Self::Vulkan,
            Self::NoOpenGl,
            Self::AnswersAside,
            Self::OwnProgram,
        ]
        .into_iter()
        .fold(0, |flags, flag| flags | flag as u32)
    }
}

/// Where the computer keeps what is needed to draw on a card.
#[derive(Clone, Copy, Debug)]
pub struct Places<'a> {
    /// The kernel's list of cards.
    pub cards: &'a Path,
    /// The Vulkan drivers' descriptions.
    pub drivers: &'a Path,
}

/// A card, through its render node: programs draw on that, and neither see
/// nor change what is on the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    /// Its folder in `/sys/class/drm`, named as the node is.
    folder: PathBuf,
    /// Vulkan's description of its driver, as `VK_DRIVER_FILES` has it.
    pub drivers: OsString,
}

impl Card {
    /// The variable that tells a machine that it has a card.
    pub const GUEST: &str = "LOSOS_APP_MACHINE_CARD";

    /// The card the screen is on, or else the first that can draw. One that
    /// a virtual machine has is not in the kernel's list.
    #[must_use]
    pub fn find() -> Option<Self> {
        let places = Places {
            cards: Path::new("/sys/class/drm"),
            drivers: Path::new("/run/opengl-driver/share/vulkan/icd.d"),
        };
        Self::among(places, std::env::var_os("VK_DRIVER_FILES").as_ref())
    }

    /// `chosen` is the person's own choice of Vulkan driver, for any card.
    fn among(places: Places, chosen: Option<&OsString>) -> Option<Self> {
        let mut cards: Vec<_> = std::fs::read_dir(places.cards)
            .ok()?
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|folder| Self::name(folder).starts_with("renderD"))
            .collect();
        cards.sort_by_key(|folder| {
            let screen = std::fs::read_to_string(folder.join("device/boot_vga"));
            (screen.is_ok_and(|yes| yes.trim() != "1"), folder.clone())
        });
        cards.into_iter().find_map(|folder| {
            let drivers = chosen
                .cloned()
                .or_else(|| Self::drivers(&folder, places.drivers))?;
            Some(Self { folder, drivers })
        })
    }

    /// In the Nix store, which the machine's container has. The folder they
    /// are linked from it has not.
    fn drivers(card: &Path, folder: &Path) -> Option<OsString> {
        let driver = card.join("device/driver").read_link().ok()?;
        let files: Vec<_> = Driver::named(&Self::name(&driver))?
            .files()
            .iter()
            .filter_map(|file| folder.join(file).canonicalize().ok())
            .collect();
        (!files.is_empty()).then(|| std::env::join_paths(files).ok())?
    }

    fn name(path: &Path) -> String {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    #[must_use]
    pub fn node(&self) -> PathBuf {
        Path::new("/dev/dri").join(Self::name(&self.folder))
    }

    /// The options of `podman run` that give it to a machine, whose `/sys`
    /// `described` is. `GUEST` tells the machine that it has one.
    pub(crate) fn options(&self, described: &Path) -> Vec<String> {
        vec![
            format!("--device={}", self.node().display()),
            format!("--volume={}:/sys:ro", described.display()),
            format!("--annotation=krun.gpu_flags={}", Passing::flags()),
            // virglrenderer's, which draws for the machine on the host.
            format!("--env=VK_DRIVER_FILES={}", self.drivers.to_string_lossy()),
            format!("--env={}=1", Self::GUEST),
        ]
    }

    /// Writes what a driver reads of the card in `/sys` into `folder`, which
    /// is all of `/sys` the machine's container has: the computer's other
    /// devices are none of an app's business.
    pub(crate) fn describe(&self, folder: &Path) -> Result<()> {
        self.copy(folder)
            .into_diagnostic()
            .wrap_err("describing the graphics card")
    }

    fn copy(&self, folder: &Path) -> std::io::Result<()> {
        let number = std::fs::read_to_string(self.folder.join("dev"))?;
        let device = folder.join("devices/card");
        std::fs::create_dir_all(device.join("drm").join(Self::name(&self.folder)))?;
        // Podman mounts the control groups here, and cannot make the folder.
        std::fs::create_dir_all(folder.join("fs/cgroup"))?;
        for file in [
            "uevent",
            "vendor",
            "device",
            "subsystem_vendor",
            "subsystem_device",
            "revision",
        ] {
            // A card that is no PCI card has not all of them.
            if let Ok(text) = std::fs::read(self.folder.join("device").join(file)) {
                std::fs::write(device.join(file), text)?;
            }
        }
        if let Ok(bus) = self.folder.join("device/subsystem").read_link() {
            symlink(
                Path::new("../../bus").join(Self::name(&bus)),
                device.join("subsystem"),
            )?;
        }
        let node = folder.join("dev/char").join(number.trim());
        std::fs::create_dir_all(&node)?;
        symlink("../../../devices/card", node.join("device"))
    }
}

#[cfg(test)]
mod tests;
