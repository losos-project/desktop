//! What the guest says of itself.

use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

/// The computer and its Windows.
pub struct System;

impl System {
    pub fn computer_name() -> String {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into())
    }

    /// "Windows 11 Pro 24H2" and the like, from the registry's own words.
    pub fn version() -> String {
        let key = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .ok();
        let read = |name: &str| -> Option<String> { key.as_ref()?.get_value(name).ok() };
        // Windows 11 still says "Windows 10" in ProductName.
        let build: u32 = read("CurrentBuildNumber")
            .and_then(|b| b.parse().ok())
            .unwrap_or(0);
        let product = read("ProductName").unwrap_or_else(|| "Windows".into());
        let product = if build >= 22000 {
            product.replace("Windows 10", "Windows 11")
        } else {
            product
        };
        match read("DisplayVersion") {
            Some(v) => format!("{product} {v}"),
            None => product,
        }
    }
}
