//! Which drivers the kernel would have for a device, and so where it goes.

use std::collections::HashMap;
use std::process::Command;

use crate::route::{route, Route};
use crate::usb::Device;

/// What modprobe said of each modalias asked about so far.
#[derive(Debug, Default)]
pub struct Drivers {
    known: HashMap<String, Vec<String>>,
}

impl Drivers {
    /// Where a device goes, by the drivers that would claim it.
    pub fn route(&mut self, device: &Device) -> Route {
        let modules: Vec<String> = device
            .modaliases()
            .flat_map(|alias| {
                self.known
                    .entry(alias.clone())
                    .or_insert_with(|| Self::modules_for(&alias))
                    .clone()
            })
            .collect();
        route(device, modules.iter().map(String::as_str))
    }

    /// The kernel-tree paths of the modules that would claim an interface
    /// with this modalias, as modprobe and modinfo find them.
    fn modules_for(alias: &str) -> Vec<String> {
        Self::lines("modprobe", &["--resolve-alias", alias])
            .into_iter()
            .flat_map(|module| Self::lines("modinfo", &["-n", &module]))
            .collect()
    }

    /// What a program prints, or nothing where it fails.
    fn lines(program: &str, args: &[&str]) -> Vec<String> {
        Command::new(program)
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map_or_default(|out| {
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
    }
}
