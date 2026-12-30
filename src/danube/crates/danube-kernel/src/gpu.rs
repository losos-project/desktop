//! virtio-gpu's DRM calls (`drm/drm.h`, `drm/virtgpu_drm.h`).

use std::ffi::{c_char, c_int, c_ulong};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};

/// The kernel's `struct drm_version`.
#[repr(C)]
struct DrmVersion {
    major: c_int,
    minor: c_int,
    patchlevel: c_int,
    name_len: libc::size_t,
    name: *mut c_char,
    date_len: libc::size_t,
    date: *mut c_char,
    desc_len: libc::size_t,
    desc: *mut c_char,
}

/// The kernel's `struct drm_virtgpu_getparam`: `value` points at an int
/// the answer is written to.
#[repr(C)]
struct VirtgpuGetparam {
    param: u64,
    value: u64,
}

/// The calls, by their number: `DRM_IOCTL_VERSION`, and `DRM_COMMAND_BASE`
/// with `DRM_VIRTGPU_GETPARAM` on top.
#[derive(Clone, Copy)]
enum Call {
    Version = 0x00,
    Getparam = 0x40 + 0x03,
}

impl Call {
    /// `_IOWR('d', nr, struct)`, for the struct a `T` is.
    const fn request<T>(self) -> c_ulong {
        (3 << 30) | ((size_of::<T>() as c_ulong) << 16) | ((b'd' as c_ulong) << 8) | self as c_ulong
    }
}

/// The major numbers of the kernel's devices
/// (Documentation/admin-guide/devices.txt).
#[derive(Clone, Copy)]
#[repr(u32)]
enum Major {
    Drm = 226,
}

/// An open DRM node whose driver is virtio-gpu.
#[derive(Debug)]
pub struct VirtioGpu(File);

impl VirtioGpu {
    /// `node`, when it is a DRM node whose driver says it is virtio-gpu.
    /// Asked first because another driver has other calls under the same
    /// numbers, which may write more than virtio-gpu's do.
    #[must_use]
    pub fn from_node(node: File) -> Option<Self> {
        let metadata = node.metadata().ok()?;
        let major = libc::major(metadata.rdev());
        if !metadata.file_type().is_char_device() || major != Major::Drm as u32 {
            return None;
        }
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
        let request = Call::Version.request::<DrmVersion>();
        // SAFETY: every DRM node takes this call with a drm_version. The
        // kernel writes at most name_len bytes into `name` and nothing into
        // the empty date and description.
        if unsafe { libc::ioctl(node.as_raw_fd(), request, &raw mut version) } != 0 {
            return None;
        }
        (name.get(..version.name_len) == Some(b"virtio_gpu".as_slice())).then_some(Self(node))
    }

    /// `VIRTGPU_PARAM_3D_FEATURES`: 0 when the machine has no 3D for its
    /// guest. `None` when the device does not say.
    #[must_use]
    pub fn features_3d(&self) -> Option<c_int> {
        let mut features: c_int = 0;
        let mut param = VirtgpuGetparam {
            param: 1,
            value: &raw mut features as u64,
        };
        let request = Call::Getparam.request::<VirtgpuGetparam>();
        // SAFETY: this is virtio-gpu, whose GETPARAM takes this struct and
        // writes one int to `features`.
        (unsafe { libc::ioctl(self.0.as_raw_fd(), request, &raw mut param) } == 0)
            .then_some(features)
    }
}

#[cfg(test)]
mod tests;
