//! The power button, libvirt's way to ask the machine to shut down.

use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tracing::info;

use super::files::read;
use super::{shutdown, Shared};

/// Reads the power button and powers the machine off when it is pressed,
/// which is how libvirt asks a machine to shut down.
pub fn power_button(shared: Arc<Shared>) {
    loop {
        let device = std::fs::read_dir("/sys/class/input")
            .ok()
            .and_then(|entries| {
                entries.flatten().find_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let label = read(e.path().join("device/name"))?;
                    (name.starts_with("event") && label.contains("Power Button"))
                        .then(|| PathBuf::from("/dev/input").join(name))
                })
            });
        let Some(device) = device else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        let Ok(mut file) = std::fs::File::open(&device) else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        info!(device = %device.display(), "watching the power button");
        // struct input_event: a timeval, then type, code and value.
        let size = std::mem::size_of::<libc::timeval>() + 8;
        let mut event = vec![0u8; size];
        while file.read_exact(&mut event).is_ok() {
            let at = std::mem::size_of::<libc::timeval>();
            let kind = u16::from_ne_bytes([event[at], event[at + 1]]);
            let code = u16::from_ne_bytes([event[at + 2], event[at + 3]]);
            let value =
                i32::from_ne_bytes([event[at + 4], event[at + 5], event[at + 6], event[at + 7]]);
            // EV_KEY, KEY_POWER, pressed.
            if kind == 1 && code == 116 && value == 1 {
                info!("the power button: powering off");
                shutdown(&shared);
                crate::power_off();
            }
        }
    }
}
