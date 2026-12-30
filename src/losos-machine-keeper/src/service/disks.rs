//! org.losos.Machines.Disks: what programs ask for that changes the machines'
//! disks.

use zbus::{Connection, interface, message::Header, zvariant::OwnedFd};

use super::Service;
use crate::{Result, error::Failure};

/// The part of the service that has the disks.
pub struct Disks(Service);

impl Disks {
    /// That of `service`.
    #[must_use]
    pub fn of(service: Service) -> Disks {
        Disks(service)
    }
}

#[interface(name = "org.losos.Machines.Disks")]
impl Disks {
    /// The machines' disks, and how many bytes each takes up.
    async fn list(
        &self,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<Vec<(String, u64)>, Failure> {
        self.0
            .managed(bus, &header, |keeper| keeper.volumes().list())
            .await
    }

    /// Makes a disk of `bytes`, over the disk `under` in the format `image`
    /// when that is not empty.
    async fn create(
        &self,
        name: String,
        bytes: u64,
        under: String,
        image: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.0
            .managed(bus, &header, move |keeper| {
                keeper.create_volume(&name, bytes, &under, &image)
            })
            .await
    }

    /// Makes a disk from an open file.
    async fn import(
        &self,
        name: String,
        from: OwnedFd,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.0
            .managed(bus, &header, move |keeper| {
                keeper.volumes().import(&name, from.into())
            })
            .await
    }

    /// Deletes a disk that no machine has.
    async fn delete(
        &self,
        name: String,
        #[zbus(connection)] bus: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> Result<(), Failure> {
        self.0
            .managed(bus, &header, move |keeper| keeper.delete_volume(&name))
            .await
    }
}
