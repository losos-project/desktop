//! What GTK draws an app with.

use std::path::Path;

/// GTK tries Vulkan first, then OpenGL. Without a graphics card it loads
/// Mesa and LLVM for both, finds that they draw on the processor, and still
/// takes Vulkan. That is more than half of a start and of an app's memory.
#[derive(Debug)]
pub struct Drawing;

impl Drawing {
    /// GTK's variable for it. An app's own setting and the person's win.
    pub const fn variable() -> &'static str {
        "GSK_RENDERER"
    }

    /// What needs neither Vulkan nor OpenGL.
    pub const fn on_the_processor() -> &'static str {
        "cairo"
    }

    /// Whether this computer has a card that can draw.
    pub fn has_card() -> bool {
        Self::among(Path::new("/sys/class/drm"))
    }

    fn among(cards: &Path) -> bool {
        let cards = std::fs::read_dir(cards).into_iter().flatten().flatten();
        cards
            .filter(|card| card.file_name().to_string_lossy().starts_with("renderD"))
            .any(|card| Self::draws(&card.path().join("device")))
    }

    /// The kernel lists a virtual machine's plain display as a card that
    /// draws, and so its stand-ins for one, which newer kernels all have on a
    /// driver of one name. The first feature virtio's has, or has not, is 3D.
    fn draws(device: &Path) -> bool {
        let driver = device.join("driver").read_link().unwrap_or_default();
        match driver.file_name().and_then(|name| name.to_str()) {
            Some("virtio_gpu") => Self::has_3d(device),
            // Linux 7.4 names the slot that the display is in, and the
            // display itself is in there.
            Some("virtio-pci") => {
                let parts = std::fs::read_dir(device).into_iter().flatten().flatten();
                parts
                    .filter(|part| part.file_name().to_string_lossy().starts_with("virtio"))
                    .any(|part| Self::has_3d(&part.path()))
            }
            Some("faux_driver" | "vgem" | "vkms") => false,
            _ => true,
        }
    }

    fn has_3d(display: &Path) -> bool {
        std::fs::read_to_string(display.join("features"))
            .is_ok_and(|features| features.starts_with('1'))
    }
}

#[cfg(test)]
mod tests;
