//! Whether GitHub attested a release (docs/releases.md, "Attestations").
//! GitHub signs, for each immutable release, which repository it is of and the
//! hash of every file. [`Policy::check`] takes that only when it leads to the
//! root certificate `LosOS` carries and names the manifest to install from.
#![no_std]

extern crate alloc;

mod bundle;
mod certificates;
mod document;
mod identifier;
mod policy;
mod purpose;
mod refusal;
mod statement;
mod timestamp;

pub use policy::Policy;
pub use refusal::Refusal;

#[cfg(test)]
mod tests;
