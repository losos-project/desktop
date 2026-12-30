//! The devices, by kind.

use super::{
    Address, Card, Controller, Devices, Disk, Evdev, Extra, Folder, HostPci, HostUsb, Screen,
    UsbController, Video,
};

impl Devices {
    /// Ports and bridges.
    #[must_use]
    pub fn controllers(&self) -> &[Controller] {
        &self.controllers
    }

    /// Disks and CDs.
    #[must_use]
    pub fn disks(&self) -> &[Disk] {
        &self.disks
    }

    /// The SCSI controller's place, when it has one.
    #[must_use]
    pub fn scsi(&self) -> Option<Address> {
        self.scsi
    }

    /// Network cards.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// Whether it has a vsock address, and which one when that is fixed.
    #[must_use]
    pub fn vsock(&self) -> Option<(Option<u32>, Option<Address>)> {
        self.vsock
    }

    /// How its picture is shown.
    #[must_use]
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// What it draws with.
    #[must_use]
    pub fn video(&self) -> &Video {
        &self.video
    }

    /// Keyboards and pointers of the computer's.
    #[must_use]
    pub fn evdev(&self) -> &[Evdev] {
        &self.evdev
    }

    /// PCI devices of the computer's.
    #[must_use]
    pub fn pci(&self) -> &[HostPci] {
        &self.pci
    }

    /// USB devices of the computer's.
    #[must_use]
    pub fn usb(&self) -> &[HostUsb] {
        &self.usb
    }

    /// Its USB ports.
    #[must_use]
    pub fn ports(&self) -> UsbController {
        self.ports
    }

    /// How many devices a viewer can hand it over SPICE.
    #[must_use]
    pub fn redirected(&self) -> usize {
        self.redirected
    }

    /// Folders of the computer's.
    #[must_use]
    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// Memory that it shares with the computer, and how many MiB.
    #[must_use]
    pub fn shared(&self) -> Option<&(String, u64)> {
        self.shared.as_ref()
    }

    /// What else it has.
    #[must_use]
    pub fn extras(&self) -> &[Extra] {
        &self.extras
    }

    /// The places of its other PCI devices, by their element's name.
    #[must_use]
    pub fn places(&self) -> &[(String, Address)] {
        &self.places
    }
}
