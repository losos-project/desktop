//! The names an app takes on a bus that is not to know of it.

use zbus::message::{Header, Type};

use crate::message::Message;
use crate::session::Session;

impl<D> Session<'_, D> {
    /// Whether `header` is of a call that takes or gives back one of the
    /// names that stay in this machine ([`crate::owned::Owned`]).
    pub fn stays(&self, header: &Header<'_>, message: &Message) -> bool {
        header.message_type() == Type::MethodCall
            && header
                .destination()
                .is_some_and(|name| name.as_str() == "org.freedesktop.DBus")
            && header
                .member()
                .is_some_and(|m| matches!(m.as_str(), "RequestName" | "ReleaseName"))
            && message.name().is_some_and(|name| self.keeps(&name))
    }

    /// Says that the name is the app's now, or that it was. Both are 1.
    pub fn give(&self, header: &Header<'_>) -> zbus::Result<()> {
        self.reply(header, "org.freedesktop.DBus", &1_u32)
    }
}

#[cfg(test)]
mod tests;
