//! A request under way, as the object that portals give out for one.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use zbus::{message::Header, names::OwnedUniqueName};

/// The object on the bus, which only the program that asked may close.
#[derive(Debug)]
pub struct Request {
    owner: OwnedUniqueName,
    closed: Arc<AtomicBool>,
}

impl Request {
    pub const fn new(owner: OwnedUniqueName, closed: Arc<AtomicBool>) -> Self {
        Self { owner, closed }
    }
}

#[zbus::interface(name = "org.freedesktop.portal.Request")]
impl Request {
    /// Closes the question. A package the person said yes to still opens.
    fn close(&self, #[zbus(header)] header: Header<'_>) {
        let is_owner = |from: Header| from.sender() == Some(&*self.owner);
        if is_owner(header) {
            self.closed.store(true, Ordering::Relaxed);
        }
    }
}
