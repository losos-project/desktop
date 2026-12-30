//! Whether the GPU can draw, which decides if the browser gets /dev/dri.

use std::fs::OpenOptions;
use std::path::Path;

use danube_kernel::VirtioGpu;

/// Whether Mesa can draw with this machine's GPU, so the browser gets
/// /dev/dri. A virtual machine's virtio-gpu without 3D (QEMU's `-vga
/// virtio`, virt-manager with 3D acceleration off) still has a render
/// node. Mesa has no driver for it and falls back to drawing in software on
/// that node, where the kernel refuses the dumb buffers software drawing
/// needs, so WebKit's GBM buffers all fail and every page stays blank.
/// Without /dev/dri, Mesa draws in software on its own and WebKit hands
/// pages over in shared memory, which works anywhere. A render node of any
/// other kind, or a machine with only primary nodes, keeps the GPU.
pub(super) fn gpu_draws(dri: &Path) -> bool {
    gpu_draws_with(dri, virtio_3d_features)
}

pub(super) fn gpu_draws_with(
    dri: &Path,
    mut probe: impl FnMut(&Path) -> Option<libc::c_int>,
) -> bool {
    let Ok(entries) = std::fs::read_dir(dri) else {
        return true;
    };
    let mut nodes = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("renderD"))
        .peekable();
    nodes.peek().is_none() || nodes.any(|e| !matches!(probe(&e.path()), Some(0)))
}

/// Virtio-gpu's 3D features, or `None` if the node is not a working virtio-gpu node.
fn virtio_3d_features(node: &Path) -> Option<libc::c_int> {
    let node = OpenOptions::new().read(true).write(true).open(node).ok()?;
    VirtioGpu::from_node(node)?.features_3d()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtio_gpu_with_3d_is_kept() {
        let dir = std::env::temp_dir().join(format!("danube-3d-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("renderD128"), "").unwrap();

        assert!(gpu_draws_with(&dir, |_| Some(1)));

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_drawable_render_node_keeps_a_mixed_gpu_setup() {
        let dir = std::env::temp_dir().join(format!("danube-mixed-gpu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("renderD128"), "").unwrap();
        std::fs::write(dir.join("renderD129"), "").unwrap();

        assert!(gpu_draws_with(&dir, |node| {
            match node.file_name().unwrap().to_str().unwrap() {
                "renderD128" => Some(0),
                "renderD129" => None,
                _ => unreachable!(),
            }
        }));

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_gpu_is_kept_when_no_render_node_is_known_not_to_draw() {
        let dir = std::env::temp_dir().join(format!("danube-dri-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // No render node: primary nodes or none, Mesa manages either way.
        assert!(gpu_draws_with(&dir, |_| Some(0)));
        // A render node that answers no DRM ioctl is not virtio-gpu.
        std::fs::write(dir.join("renderD128"), "").unwrap();
        assert!(gpu_draws_with(&dir, |_| None));
        assert!(gpu_draws_with(&dir.join("missing"), |_| Some(0)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
