//! v4l2loopback's control device (`v4l2loopback.h`).

use std::fs::OpenOptions;
use std::io;
use std::mem::size_of;

use crate::device::Device;

/// _IOW('~', 1, struct `v4l2_loopback_config`) and _IOW('~', 2, __u32),
/// whose argument is passed by value.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Request {
    Add = 0x4048_7e01,
    Remove = 0x4004_7e02,
}

/// struct `v4l2_loopback_config`.
#[repr(C)]
struct Config {
    output_nr: i32,
    unused: i32,
    card_label: [u8; 32],
    min_width: u32,
    max_width: u32,
    min_height: u32,
    max_height: u32,
    max_buffers: i32,
    max_openers: i32,
    debug: i32,
    announce_all_caps: i32,
}

/// v4l2loopback's control device, which makes and removes video devices.
///
/// The device's number is not fixed, so nothing about an open file says that
/// it is this one: only [`Self::open`] makes one of these.
#[derive(Debug)]
pub struct LoopbackControl(Device);

impl LoopbackControl {
    /// Opens /dev/v4l2loopback.
    ///
    /// # Errors
    /// When the module is not loaded, or this user may not open it.
    pub fn open() -> io::Result<Self> {
        let control = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/v4l2loopback")?;
        Ok(Self(Device::known(control)))
    }

    /// The same open device again.
    ///
    /// # Errors
    /// When no descriptor is free.
    pub fn try_clone(&self) -> io::Result<Self> {
        self.0
            .file()
            .try_clone()
            .map(|control| Self(Device::known(control)))
    }

    /// Makes a device called `label` and returns N of its /dev/videoN. It is
    /// a capture device once it has a frame.
    ///
    /// # Errors
    /// When `label` is over 31 bytes, or the module makes no device.
    pub fn add(&self, label: &str) -> io::Result<i32> {
        const { assert!(size_of::<Config>() == 72) }
        // Every setting is left to the module, and the device announces only
        // what it can do now.
        let mut config = Config {
            output_nr: -1,
            unused: -1,
            card_label: Self::card_label(label)?,
            min_width: 0,
            max_width: 0,
            min_height: 0,
            max_height: 0,
            max_buffers: 0,
            max_openers: 0,
            debug: 0,
            announce_all_caps: 0,
        };
        // SAFETY: this is v4l2loopback's control device, whose ADD takes a
        // v4l2_loopback_config, which `Config` is laid out as.
        unsafe { self.0.call(Request::Add as libc::c_ulong, &mut config) }
    }

    /// Removes /dev/video`nr`, if it is one of the module's.
    ///
    /// # Errors
    /// When it is not, or a program has it open.
    pub fn remove(&self, nr: i32) -> io::Result<()> {
        // SAFETY: this is v4l2loopback's control device, whose REMOVE takes
        // the number itself and no pointer.
        unsafe { self.0.call_with(Request::Remove as libc::c_ulong, nr) }.map(drop)
    }

    /// `label` as the module keeps it: 32 bytes, the last of them 0.
    fn card_label(label: &str) -> io::Result<[u8; 32]> {
        let mut card = [0; 32];
        if label.len() >= card.len() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        card[..label.len()].copy_from_slice(label.as_bytes());
        Ok(card)
    }
}

#[cfg(test)]
mod tests;
