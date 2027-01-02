//! The kernel's drivers whose cards a machine can draw on.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// A card without 3D has nothing to give, and is none of these.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Driver {
    Amd,
    Intel,
    Nouveau,
    /// NVIDIA's own, which shares what it draws since its version 570.86.
    Nvidia,
}

impl Driver {
    /// The driver of a card, by its folder in `/sys/class/drm`.
    pub(super) fn of(card: &Path) -> Option<Self> {
        let driver = card.join("device/driver").read_link().ok()?;
        match driver.file_name()?.to_str()? {
            "amdgpu" => Some(Self::Amd),
            "i915" | "xe" => Some(Self::Intel),
            "nouveau" => Some(Self::Nouveau),
            "nvidia" => Some(Self::Nvidia),
            _ => None,
        }
    }

    /// What the Vulkan drivers for these cards are called.
    pub(super) const fn files(self) -> &'static [&'static str] {
        match self {
            Self::Amd => &["radeon_icd.x86_64.json"],
            Self::Intel => &["intel_icd.x86_64.json", "intel_hasvk_icd.x86_64.json"],
            Self::Nouveau => &["nouveau_icd.x86_64.json"],
            Self::Nvidia => &["nvidia_icd.json"],
        }
    }

    /// What a program opens to draw, beside the render node. NVIDIA's has a
    /// device for all its cards and one for each, numbered in `listed`. None
    /// if the card is not there. CUDA's and the screen's stay out of reach.
    pub(super) fn nodes(self, card: &Path, listed: &Path) -> Option<Vec<PathBuf>> {
        if self != Self::Nvidia {
            return Some(Vec::new());
        }
        let about = listed.join(Self::place(card)?).join("information");
        let about = std::fs::read_to_string(about).ok()?;
        let number = about
            .lines()
            .find_map(|line| line.strip_prefix("Device Minor:"))?;
        let number: u32 = number.trim().parse().ok()?;
        let devices = Path::new("/dev");
        Some(vec![
            devices.join("nvidiactl"),
            devices.join(format!("nvidia{number}")),
        ])
    }

    /// Where the card is on its bus, as `0000:01:00.0`.
    pub(super) fn place(card: &Path) -> Option<OsString> {
        let device = card.join("device").canonicalize().ok()?;
        device.file_name().map(Into::into)
    }
}
