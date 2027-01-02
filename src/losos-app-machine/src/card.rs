//! The computer's graphics card, for an app that asks for it.

mod driver;

use std::ffi::OsString;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use miette::{Context, IntoDiagnostic, Result};

use driver::Driver;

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
struct Places<'a> {
    /// The kernel's list of cards.
    cards: &'a Path,
    /// The Vulkan drivers' descriptions.
    drivers: &'a Path,
    /// What NVIDIA's own driver says of its cards.
    nvidia: &'a Path,
}

/// A card, through its render node: programs draw on that, and neither see
/// nor change what is on the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Card {
    /// Its folder in `/sys/class/drm`, named as the node is.
    folder: PathBuf,
    /// Vulkan's description of its driver, as `VK_DRIVER_FILES` has it.
    pub drivers: OsString,
    /// What else its driver opens, beside the render node.
    beside: Vec<PathBuf>,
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
            nvidia: Path::new("/proc/driver/nvidia/gpus"),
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
            let driver = Driver::of(&folder);
            let drivers = chosen
                .cloned()
                .or_else(|| Self::drivers(driver?, places.drivers))?;
            let beside = driver.map_or_else(
                || Some(Vec::new()),
                |driver| driver.nodes(&folder, places.nvidia),
            )?;
            Some(Self {
                folder,
                drivers,
                beside,
            })
        })
    }

    /// In the Nix store, which the machine's container has. The folder they
    /// are linked from it has not.
    fn drivers(driver: Driver, folder: &Path) -> Option<OsString> {
        let files: Vec<_> = driver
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
        let mut options = vec![
            format!("--device={}", self.node().display()),
            format!("--volume={}:/sys:ro", described.display()),
            format!("--annotation=krun.gpu_flags={}", Passing::flags()),
            // virglrenderer's, which draws for the machine on the host.
            format!("--env=VK_DRIVER_FILES={}", self.drivers.to_string_lossy()),
            format!("--env={}=1", Self::GUEST),
        ];
        let beside = self.beside.iter();
        options.extend(beside.map(|node| format!("--device={}", node.display())));
        options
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
            "class",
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
            // NVIDIA's looks for its card in the list of its bus.
            if let Some(place) = Driver::place(&self.folder)
                && !self.beside.is_empty()
            {
                let listed = folder.join("bus").join(Self::name(&bus)).join("devices");
                std::fs::create_dir_all(&listed)?;
                symlink("../../../devices/card", listed.join(place))?;
            }
        }
        let node = folder.join("dev/char").join(number.trim());
        std::fs::create_dir_all(&node)?;
        symlink("../../../devices/card", node.join("device"))
    }
}

#[cfg(test)]
mod tests;
