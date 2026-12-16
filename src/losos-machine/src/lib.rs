//! The machines of a desktop: the persistent virtual machines of a person's
//! work, each made from a template with a copy-on-write disk of its own.
//!
//! Everything goes through libvirt's own protocol (`losos-libvirt`): the
//! machine's definition, its volumes in the `default` pool and the upload of a
//! template into it, so the daemon, not the person, owns what it makes.

mod args;
mod create;
mod create_args;
mod host;
mod image;
mod kinds;
mod machines;
mod name;
mod names;
mod spec;
mod store;
mod xml;

pub use args::{Command, CreateArgs};
pub use create::Creation;
pub use host::Host;
pub use image::{Media, Template};
pub use kinds::{DiskFormat, Firmware, Label, System};
pub use machines::Machines;
pub use name::Name;
pub use names::Names;
pub use spec::{Source, Spec};
pub use store::Store;
pub use xml::{Definition, VolumeXml, Xml};

#[cfg(test)]
mod tests;
