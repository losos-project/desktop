//! What is not the right device is refused before the kernel is asked.

use std::fs::File;

use losos_device_calls::{UsbHub, VideoOutput};

#[test]
fn another_file_or_device_is_neither_a_hub_nor_a_video_output() {
    for path in ["/dev/null", "/"] {
        let hub = UsbHub::from_node(File::open(path).unwrap()).unwrap_err();
        let video = VideoOutput::from_node(File::open(path).unwrap()).unwrap_err();
        // The error the kernel gives for an ioctl a device does not know.
        assert_eq!(hub.raw_os_error(), Some(libc::ENOTTY));
        assert_eq!(video.raw_os_error(), Some(libc::ENOTTY));
    }
}
