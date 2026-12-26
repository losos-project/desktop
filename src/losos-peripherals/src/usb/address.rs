//! Where a device is: the kernel's name for its port, and the PCI
//! functions on its path in sysfs.

use std::path::Path;

/// `1-2`, `3-1.4.2`: a bus number, a dash, and port numbers joined by dots.
#[must_use]
pub fn is_busid(name: &str) -> bool {
    let Some((bus, ports)) = name.split_once('-') else {
        return false;
    };
    !bus.is_empty()
        && bus.bytes().all(|b| b.is_ascii_digit())
        && !ports.is_empty()
        && ports
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// `0000:00:14.0`: a PCI function's address.
#[must_use]
pub fn is_pci_address(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 12
        && b[4] == b':'
        && b[7] == b':'
        && b[10] == b'.'
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10) || c.is_ascii_hexdigit())
}

/// The PCI function nearest the root hub in a device's sysfs path: the
/// controller, the component just before `usbN`.
#[must_use]
pub fn controller_of(path: &Path) -> Option<String> {
    let parts: Vec<&str> = path.iter().filter_map(|c| c.to_str()).collect();
    let root = parts
        .iter()
        .position(|p| p.starts_with("usb") && p[3..].parse::<u32>().is_ok())?;
    parts[..root]
        .iter()
        .rev()
        .find(|p| is_pci_address(p))
        .map(|p| (*p).to_owned())
}

/// Every PCI function on a sysfs path, outermost first: the bridges and
/// the device a block or input device sits under.
pub fn pci_functions(path: &Path) -> impl Iterator<Item = String> + '_ {
    path.iter()
        .filter_map(|c| c.to_str())
        .filter(|c| is_pci_address(c))
        .map(str::to_owned)
}
