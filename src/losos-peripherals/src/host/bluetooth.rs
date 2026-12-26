//! Whether Bluetooth is on, and turning it on and off.

use std::fs;

use tracing::{info, warn};

use super::Router;
use crate::machines;
use crate::route::Route;

/// What the router shares with the threads answering bluetoothctl.
#[derive(Clone, Debug, Default)]
pub(super) struct Bluetooth {
    pub(super) on: bool,
    /// The radio's name, when there is one.
    pub(super) radio: Option<String>,
}

impl Router {
    pub(super) fn set_bluetooth(&mut self, on: bool) {
        self.bluetooth.lock().expect("not poisoned").on = on;
        let write = fs::create_dir_all(&self.config.state).and_then(|()| {
            fs::write(
                self.config.state.join("bluetooth"),
                if on { "on\n" } else { "off\n" },
            )
        });
        if let Err(e) = write {
            warn!(error = %e, "cannot keep whether Bluetooth is on");
        }
        let unit = self.config.bluetooth.unit.clone();
        if on {
            info!("Bluetooth on");
            Self::start(&unit);
            // A laptop's radio is on its own USB controller, inside.
            self.start_usb();
            let parked: Vec<_> = self
                .placed
                .iter()
                .filter(|(_, p)| p.route == Route::Bluetooth && p.parked)
                .map(|(k, _)| k.clone())
                .collect();
            for key in parked {
                if let Some(p) = self.placed.remove(&key) {
                    self.place(key.0, p.device, p.route);
                }
            }
        } else {
            info!("Bluetooth off");
            if let Err(e) = machines::unit("stop", &unit) {
                warn!(error = %e, "cannot stop the Bluetooth machine");
            }
            for p in self
                .placed
                .values_mut()
                .filter(|p| p.route == Route::Bluetooth)
            {
                p.machine = None;
                p.pending = false;
                p.parked = true;
            }
        }
    }
}
