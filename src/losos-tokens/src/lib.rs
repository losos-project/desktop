//! What `losos-tokens` decides, apart from the sockets and devices it
//! decides it for: the frames it sends machines, the CTAPHID it reads to
//! keep machines' conversations with a key apart, the uhid events a machine
//! makes its copy of a key with, what the host's sysfs and the machines'
//! records say, and which machine's localhost a forwarded port goes to.

pub mod ctaphid;
mod frame;
mod hid;
mod localhost;
mod readers;
mod router;
pub mod uhid;

pub use frame::Frame;
pub use hid::{free_key, is_fido_descriptor, parse_hid_uevent, HidInfo};
pub use localhost::{listening, Services};
pub use readers::{active_uid, Lease};
pub use router::Router;

/// The vsock port machines reach the host's security keys on.
pub const KEYS_PORT: u32 = 7370;
/// The vsock port machines reach the host's pcscd on.
pub const SMART_CARDS_PORT: u32 = 7371;
/// The vsock port the host reaches a program on a machine's localhost on,
/// such as the eID client a page hands a sign-in to (docs/tokens.md,
/// "Hand-offs between apps").
pub const LOCALHOST_PORT: u32 = 7372;
/// The vsock port the eID machine serves the eID card's PKCS#11 module on,
/// for signing in to the computer (docs/tokens.md, "Signing in with the
/// eID").
pub const PKCS11_PORT: u32 = 7373;
/// vsock ports below this one may be bound only with `CAP_NET_BIND_SERVICE`,
/// as with TCP: a connection from one is from a privileged program.
pub const PRIVILEGED_PORTS: u32 = 1024;

/// The size of every CTAPHID report, in and out, on every FIDO key.
pub const REPORT_LEN: usize = 64;
/// What a machine's copy of a key says it is connected through, in
/// `HID_PHYS`. The host never relays a device that says it, so a host that
/// is itself a machine, or a test that runs both ends on one kernel, does
/// not hand a key back to where it came from.
pub const RELAYED_PHYS: &str = "losos-tokens";
