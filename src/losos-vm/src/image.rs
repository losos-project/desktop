//! The images of discs, plugged into a running machine as USB drives that
//! can only be read.

use std::os::fd::BorrowedFd;

use serde_json::json;

use crate::{Monitor, Result};

/// The image of a disc, by the serial that the machine knows it by.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Image<'a> {
    serial: &'a str,
}

impl<'a> Image<'a> {
    /// The one with `serial`: 20 letters and digits at most, and no other
    /// image's in this machine.
    #[must_use]
    pub fn new(serial: &'a str) -> Image<'a> {
        Image { serial }
    }

    fn id(self) -> String {
        format!("image-{}", self.serial)
    }
}

impl Monitor {
    /// Plugs `image` in, whose file is open as `file`, only to be read.
    ///
    /// # Errors
    /// QEMU refuses.
    pub fn insert_image(&mut self, image: &Image, file: BorrowedFd) -> Result<()> {
        let id = image.id();
        let set = self.hand(file)?;
        let plugged = self.attach(
            &json!({
                "driver": "raw", "node-name": id, "read-only": true,
                "file": {
                    "driver": "file", "filename": format!("/dev/fdset/{set}"),
                    "read-only": true, "locking": "off",
                },
            }),
            &json!({
                "driver": "usb-storage", "id": id, "bus": "usb.0", "drive": id,
                "serial": image.serial,
            }),
        );
        // QEMU has its own copy by now, or has no use for this one.
        self.run("remove-fd", &json!({ "fdset-id": set }))?;
        plugged
    }

    /// Takes it out again. One that is out already is no failure.
    ///
    /// # Errors
    /// QEMU refuses for another reason, or the machine does not let it go.
    pub fn take_out_image(&mut self, image: &Image) -> Result<()> {
        self.pull(&image.id())
    }
}
