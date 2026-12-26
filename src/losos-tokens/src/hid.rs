//! The host's hidraw devices: which are FIDO keys, what the kernel says about
//! each, and the number each gets.

use std::collections::BTreeSet;

/// The smallest key number no key has, out of 256.
#[must_use]
pub fn free_key(used: &BTreeSet<u8>) -> Option<u8> {
    (0..=u8::MAX).find(|k| !used.contains(k))
}

/// The FIDO usage page, 0xF1D0, as the first item of a report descriptor
/// declares it. Every FIDO key's HID interface starts this way, which is how
/// libfido2 and systemd's `fido_id` tell one from a keyboard.
#[must_use]
pub fn is_fido_descriptor(descriptor: &[u8]) -> bool {
    descriptor.starts_with(&[0x06, 0xd0, 0xf1])
}

/// A hidraw device's `HID_ID`, `HID_NAME` and `HID_PHYS`, from its HID
/// parent's uevent.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HidInfo {
    pub vendor: u32,
    pub product: u32,
    pub name: String,
    pub phys: String,
}

#[must_use]
pub fn parse_hid_uevent(uevent: &str) -> HidInfo {
    let mut info = HidInfo::default();
    for line in uevent.lines() {
        if let Some(id) = line.strip_prefix("HID_ID=") {
            // bus:vendor:product, in hex.
            let mut parts = id.split(':').skip(1);
            let mut hex = || {
                parts
                    .next()
                    .and_then(|p| u32::from_str_radix(p, 16).ok())
                    .unwrap_or(0)
            };
            info.vendor = hex();
            info.product = hex();
        } else if let Some(name) = line.strip_prefix("HID_NAME=") {
            name.clone_into(&mut info.name);
        } else if let Some(phys) = line.strip_prefix("HID_PHYS=") {
            phys.clone_into(&mut info.phys);
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uhid;

    #[test]
    fn keys_take_the_smallest_free_number() {
        assert_eq!(free_key(&BTreeSet::new()), Some(0));
        assert_eq!(free_key(&[0, 1, 3].into()), Some(2));
        assert_eq!(free_key(&(0..=u8::MAX).collect()), None);
    }

    #[test]
    fn fido_keys_are_told_by_their_descriptor() {
        assert!(is_fido_descriptor(&uhid::FIDO_DESCRIPTOR));
        // A keyboard's: Generic Desktop, Keyboard.
        assert!(!is_fido_descriptor(&[0x05, 0x01, 0x09, 0x06, 0xa1, 0x01]));
    }

    #[test]
    fn hid_uevents() {
        let info = parse_hid_uevent(
            "DRIVER=hid-generic\nHID_ID=0003:00001050:00000407\n\
             HID_NAME=Yubico YubiKey OTP+FIDO+CCID\nHID_PHYS=usb-0000:00:14.0-1/input1\n",
        );
        assert_eq!(
            info,
            HidInfo {
                vendor: 0x1050,
                product: 0x0407,
                name: "Yubico YubiKey OTP+FIDO+CCID".into(),
                phys: "usb-0000:00:14.0-1/input1".into(),
            }
        );
    }
}
