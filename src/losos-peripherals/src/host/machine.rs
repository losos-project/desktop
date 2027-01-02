//! Which machine a device goes to: its route by the drivers that would
//! claim it, and the machine for that route, started if it is not running.

use std::io;

use tracing::{info, warn};

use super::{Router, DISPOSABLE};
use crate::bridge::Bridged;
use crate::machines;
use crate::route::Route;
use crate::usb::Device;

impl Router {
    pub(super) fn route(&mut self, device: &Device) -> Route {
        self.drivers.route(device)
    }

    pub(super) fn start(unit: &str) {
        if let Err(e) = machines::unit("start", unit) {
            warn!(unit, error = %e, "cannot start a machine");
        }
    }

    /// The machine for `route`: a service machine's, started if it is
    /// not running, or a new disposable one's.
    pub(super) fn machine_for(&mut self, route: Route) -> io::Result<(String, u32, Option<u32>)> {
        let c = &self.config;
        let fixed = match route {
            Route::Network => Some(&c.network),
            Route::Bluetooth => Some(&c.bluetooth),
            Route::Storage => Some(&c.storage),
            _ => None,
        };
        if let Some(m) = fixed {
            let m = m.clone();
            Self::start(&m.unit);
            return Ok((m.name, m.cid, None));
        }
        let cid = self
            .free_cids
            .pop_first()
            .ok_or_else(|| io::Error::other("every disposable machine's address is taken"))?;
        let name = format!("{DISPOSABLE}{cid}");
        let stack = self.config.disposables.get(&route);
        let template = stack.map_or(&self.config.disposable, |d| &d.unit);
        if let Err(e) = machines::start_disposable(template, cid) {
            self.free_cids.insert(cid);
            return Err(e);
        }
        info!(machine = %name, ?route, "started a disposable machine");
        if let Some(stack) = stack {
            let bridged = stack
                .bridges
                .iter()
                .map(|b| Bridged::open(b, cid, &name))
                .collect();
            self.bridges.insert(cid, bridged);
        }
        Ok((name, cid, Some(cid)))
    }

    pub(super) fn unit_of(&self, machine: &str) -> Option<String> {
        let c = &self.config;
        [&c.network, &c.bluetooth, &c.storage]
            .into_iter()
            .find(|m| m.name == machine)
            .map(|m| m.unit.clone())
    }

    pub(super) fn cid_of(&self, machine: &str) -> Option<u32> {
        let c = &self.config;
        [&c.network, &c.bluetooth, &c.storage]
            .into_iter()
            .find(|m| m.name == machine)
            .map(|m| m.cid)
            .or_else(|| machine.strip_prefix(DISPOSABLE)?.parse().ok())
    }
}
