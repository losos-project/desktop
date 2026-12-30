//! This computer's resolved, which asks the local network.

use std::sync::OnceLock;
use std::time::Duration;

use zbus::blocking::{Connection, connection::Builder};

use super::name::Name;
use super::question::Kind;
use super::record::Record;

/// Its link, its class, its kind and all of it.
type Found = (i32, u16, u16, Vec<u8>);

/// Who knows what there is to a name.
pub trait Lookup {
    fn records(&self, name: &Name, kind: Kind) -> Vec<Record>;
}

/// The host's system bus, once an app has asked something.
#[derive(Debug, Default)]
pub struct Resolved(OnceLock<Option<Connection>>);

impl Resolved {
    fn bus(&self) -> Option<&Connection> {
        let connect = || {
            // Longer than resolved asks the network for.
            let patience = Duration::from_secs(10);
            let bus = Builder::system()?.method_timeout(patience).build();
            bus.inspect_err(|error| tracing::warn!(%error, "no way to resolved"))
        };
        self.0.get_or_init(|| connect().ok()).as_ref()
    }

    fn ask(&self, name: &Name, kind: Kind) -> zbus::Result<Vec<Vec<u8>>> {
        let Some(bus) = self.bus() else {
            return Ok(Vec::new());
        };
        let (any_link, internet) = (0_i32, 1_u16);
        // Over mDNS alone, IPv4 and IPv6: `SD_RESOLVED_MDNS`.
        let near = 1_u64 << 3 | 1 << 4;
        let reply = bus.call_method(
            Some("org.freedesktop.resolve1"),
            "/org/freedesktop/resolve1",
            Some("org.freedesktop.resolve1.Manager"),
            "ResolveRecord",
            &(any_link, name.to_string(), internet, kind.number(), near),
        )?;
        let (records, _): (Vec<Found>, u64) = reply.body().deserialize()?;
        Ok(records.into_iter().map(|(.., record)| record).collect())
    }
}

impl Lookup for Resolved {
    /// None when nobody on the network answered.
    fn records(&self, name: &Name, kind: Kind) -> Vec<Record> {
        let found = self.ask(name, kind).unwrap_or_else(|error| {
            tracing::debug!(%error, %name, "resolved found nothing");
            Vec::new()
        });
        let mut records: Vec<Record> = Vec::new();
        for record in found.into_iter().filter_map(Record::read) {
            // A computer on two of this one's networks is there twice.
            if !records.contains(&record) {
                records.push(record);
            }
        }
        records
    }
}
