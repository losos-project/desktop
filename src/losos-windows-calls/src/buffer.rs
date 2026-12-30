//! Memory the disk driver's calls read structs from and write them to.

use std::ffi::c_void;

use windows_sys::Win32::System::Ioctl::{
    DISK_GEOMETRY_EX, DRIVE_LAYOUT_INFORMATION_EX, PARTITION_INFORMATION_EX, VOLUME_DISK_EXTENTS,
};

/// A struct that any bytes are a valid value of.
///
/// # Safety
/// Every field, in unions too, is an integer or made of integers.
pub(crate) unsafe trait Plain: Copy {}

// SAFETY: integers, and GUIDs, which are integers.
unsafe impl Plain for DISK_GEOMETRY_EX {}
// SAFETY: as above.
unsafe impl Plain for DRIVE_LAYOUT_INFORMATION_EX {}
// SAFETY: as above.
unsafe impl Plain for PARTITION_INFORMATION_EX {}
// SAFETY: as above.
unsafe impl Plain for VOLUME_DISK_EXTENTS {}

/// Zeroed memory aligned for those structs.
pub(crate) struct Buffer(Vec<u64>);

impl Buffer {
    /// At least `bytes` of it.
    pub(crate) fn zeroed(bytes: usize) -> Self {
        Self(vec![0; bytes.div_ceil(8)])
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len() * 8
    }

    pub(crate) fn as_ptr(&self) -> *const c_void {
        self.0.as_ptr().cast()
    }

    pub(crate) fn as_mut_ptr(&mut self) -> *mut c_void {
        self.0.as_mut_ptr().cast()
    }

    /// Whether a `T` at byte `at` lies inside.
    fn holds<T>(&self, at: usize) -> bool {
        at.checked_add(size_of::<T>())
            .is_some_and(|end| end <= self.len())
    }

    /// The `T` at byte `at`; `None` when it would reach past the end.
    pub(crate) fn read<T: Plain>(&self, at: usize) -> Option<T> {
        // SAFETY: the bytes lie inside, start out as zeros and are only
        // written as structs since, and any bytes are a `T`.
        self.holds::<T>(at)
            .then(|| unsafe { self.as_ptr().byte_add(at).cast::<T>().read_unaligned() })
    }

    /// Puts `value` at byte `at`; `None` when it would reach past the end.
    pub(crate) fn write<T: Plain>(&mut self, at: usize, value: T) -> Option<()> {
        // SAFETY: the bytes lie inside, and `&mut self` makes them ours.
        self.holds::<T>(at).then(|| unsafe {
            self.as_mut_ptr()
                .byte_add(at)
                .cast::<T>()
                .write_unaligned(value);
        })
    }
}

#[cfg(test)]
mod tests;
