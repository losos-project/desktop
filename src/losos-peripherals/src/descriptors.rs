//! A device's raw descriptors, read the way the kernel reads them.
//!
//! The device wrote these, and the kernel forgives most of what is wrong
//! with them. An interface this missed would be one the router did not
//! know of and the kernel bound a driver to, so where the two could
//! differ, this takes in more rather than less.

use std::collections::BTreeSet;

use crate::usb::Interface;

/// What `descriptors` holds that the router needs.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct Descriptors {
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    /// The first configuration's bConfigurationValue.
    pub configuration: u8,
    /// The first configuration's interfaces, in order.
    pub interfaces: Vec<Interface>,
}

/// The types of descriptor read here (include/uapi/linux/usb/ch9.h).
#[repr(u8)]
enum Kind {
    Device = 1,
    Configuration = 2,
    Interface = 4,
}

impl Kind {
    fn is(self, descriptor: &[u8]) -> bool {
        descriptor.get(1) == Some(&(self as u8))
    }
}

impl Descriptors {
    /// Parses the device descriptor and the first configuration's
    /// interfaces out of sysfs's `descriptors`.
    #[must_use]
    pub fn parse(raw: &[u8]) -> Option<Self> {
        // Always 18 bytes in sysfs, whatever length it claims.
        let (device, rest) = raw.split_at_checked(18)?;
        if device[0] < 18 || !Kind::Device.is(device) {
            return None;
        }
        Some(Self {
            class: device[4],
            subclass: device[5],
            protocol: device[6],
            configuration: rest.get(5).copied().unwrap_or_default(),
            interfaces: Self::interfaces(&Self::first_configuration(rest, device[17])),
        })
    }

    /// The descriptors of the first of `count` configurations. The kernel
    /// passes over a configuration descriptor inside another, so with more
    /// of them than configurations, the second begins at the last one that
    /// leaves enough for the rest. wTotalLength says nothing: the kernel
    /// goes by the one it was given when it first asked.
    fn first_configuration(rest: &[u8], count: u8) -> Vec<&[u8]> {
        let mut all: Vec<&[u8]> = Self::split(rest).collect();
        let starts: Vec<usize> = (0..all.len())
            .filter(|&i| Kind::Configuration.is(all[i]))
            .collect();
        let others = usize::from(count.max(1)) - 1;
        if starts.first() != Some(&0) {
            return Vec::new();
        }
        if others > 0 {
            let second = starts.len().saturating_sub(others).max(1);
            all.truncate(starts.get(second).copied().unwrap_or(all.len()));
        }
        all
    }

    /// The descriptors in `rest`. One longer than what is left, or shorter
    /// than its own two bytes of header, ends the walk, as it does the
    /// kernel's: a walk of what a device wrote must always move forward.
    fn split(mut rest: &[u8]) -> impl Iterator<Item = &[u8]> {
        std::iter::from_fn(move || {
            let length = usize::from(*rest.first()?);
            let (one, after) = rest.split_at_checked(length).filter(|_| length >= 2)?;
            rest = after;
            Some(one)
        })
    }

    /// Each interface at the alternate setting its driver is chosen by:
    /// setting 0, or without one the first there is (message.c,
    /// `usb_set_configuration`). One whose setting 0 comes later is listed
    /// at both, since the kernel stops reading settings after so many.
    fn interfaces(configuration: &[&[u8]]) -> Vec<Interface> {
        let mut seen = BTreeSet::new();
        let mut at_zero = BTreeSet::new();
        configuration
            .iter()
            .filter(|d| Kind::Interface.is(d) && d.len() >= 9)
            .filter(|d| seen.insert(d[2]) | (d[3] == 0 && at_zero.insert(d[2])))
            .map(|d| Interface {
                number: d[2],
                class: d[5],
                subclass: d[6],
                protocol: d[7],
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "descriptors/tests.rs"]
mod tests;
