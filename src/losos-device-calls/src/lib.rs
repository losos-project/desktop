//! The device ioctls `LosOS`'s programs need and no library wraps: claiming
//! a USB hub's ports, feeding a V4L2 video output, and making and removing
//! v4l2loopback devices. Each type holds only a device that is known to be
//! of its kind, because an ioctl's number means what the driver makes of it.

mod device;
mod loopback;
mod usb;
mod video;

pub use loopback::LoopbackControl;
pub use usb::UsbHub;
pub use video::{Event, VideoOutput};
