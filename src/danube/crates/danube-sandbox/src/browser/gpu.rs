//! Whether the GPU can draw, which decides if the browser gets /dev/dri.

use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::path::Path;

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

/// The kernel's `struct drm_version`.
#[repr(C)]
struct DrmVersion {
    major: libc::c_int,
    minor: libc::c_int,
    patchlevel: libc::c_int,
    name_len: libc::size_t,
    name: *mut libc::c_char,
    date_len: libc::size_t,
    date: *mut libc::c_char,
    desc_len: libc::size_t,
    desc: *mut libc::c_char,
}

/// The kernel's `struct drm_virtgpu_getparam`: `value` points at an int
/// the answer is written to.
#[repr(C)]
struct VirtgpuGetparam {
    param: u64,
    value: u64,
}

/// `_IOWR('d', nr, size)`.
const fn drm_iowr(nr: libc::c_ulong, size: usize) -> libc::c_ulong {
    (3 << 30) | ((size as libc::c_ulong) << 16) | ((b'd' as libc::c_ulong) << 8) | nr
}

/// Virtio-gpu's 3D features, or `None` if the node is not a working virtio-gpu node.
fn virtio_3d_features(node: &Path) -> Option<libc::c_int> {
    const DRM_IOCTL_VERSION: libc::c_ulong = drm_iowr(0x00, size_of::<DrmVersion>());
    // DRM_COMMAND_BASE + DRM_VIRTGPU_GETPARAM.
    const DRM_IOCTL_VIRTGPU_GETPARAM: libc::c_ulong =
        drm_iowr(0x40 + 0x03, size_of::<VirtgpuGetparam>());
    const VIRTGPU_PARAM_3D_FEATURES: u64 = 1;

    let Ok(file) = OpenOptions::new().read(true).write(true).open(node) else {
        return None;
    };
    let mut name = [0u8; 16];
    let mut version = DrmVersion {
        major: 0,
        minor: 0,
        patchlevel: 0,
        name_len: name.len(),
        name: name.as_mut_ptr().cast(),
        date_len: 0,
        date: std::ptr::null_mut(),
        desc_len: 0,
        desc: std::ptr::null_mut(),
    };
    // SAFETY: the kernel writes at most name_len bytes into `name` and
    // nothing into the empty date and description.
    if unsafe { libc::ioctl(file.as_raw_fd(), DRM_IOCTL_VERSION, &mut version) } != 0 {
        return None;
    }
    if name.get(..version.name_len) != Some(b"virtio_gpu".as_slice()) {
        return None;
    }
    let mut features: libc::c_int = 0;
    let mut param = VirtgpuGetparam {
        param: VIRTGPU_PARAM_3D_FEATURES,
        value: &mut features as *mut libc::c_int as u64,
    };
    // SAFETY: the kernel writes one int to `features`.
    (unsafe { libc::ioctl(file.as_raw_fd(), DRM_IOCTL_VIRTGPU_GETPARAM, &mut param) } == 0)
        .then_some(features)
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
