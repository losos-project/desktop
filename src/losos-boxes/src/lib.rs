//! LosOS boxes on the local network, found through systemd-resolved's DNS-SD
//! browser and offered as applications (docs/losos-boxes.md).
//!
//! A box announces itself as `_losos._tcp` on its front port. Boxes from
//! before that announcement only publish `_workstation._tcp`, as most Linux
//! machines running Avahi do, so each workstation is also asked for
//! `/setup/state.json`, a document only a box serves.
//!
//! The library is the part without I/O: the Varlink framing, what resolved's
//! replies mean, which boxes are present, and the `.desktop` file each one
//! gets. The program, main.rs and its modules, does the talking.

mod entry;
mod lan;
mod logins;
mod losos_box;
mod machine;
mod present;
mod probe;
mod resolved;
mod route;
mod search;
mod varlink;

pub use entry::Opens;
pub use logins::{logged_in_boxes, logged_in_hosts, remembered_boxes};
pub use losos_box::LososBox;
pub use machine::machine_cid_and_template;
pub use present::{Boxes, Change};
pub use probe::{is_box_state, ok_body, state_request};
pub use resolved::{
    browse_events, hostname_addresses, parse_resolved, resolve_parameters, txt_value, Instance,
    Resolved, Seen,
};
pub use route::{hosts_file, http_host, tls_record_len, tls_server_name};
pub use search::{box_name, encode, text_hits, text_paths, SEARCH_LIMIT};
pub use varlink::{frame, parse_reply, Reply};

/// resolved's Varlink socket, which any user may call for lookups and
/// browsing.
pub const RESOLVE_SOCKET: &str = "/run/systemd/resolve/io.systemd.Resolve";
/// Where the LosOS boxes machine reaches the host's resolved instead
/// (`relay`): a vsock port on the host, address 2.
pub const RELAY_PORT: u32 = 7351;
/// The template a machine is made from to be let through to the host's
/// resolved: the LosOS boxes machine's (nixos/guest/boxes.nix).
pub const MACHINE_TEMPLATE: &str = "losos-boxes";
/// Where that machine tells the host which names are boxes (`route`), so
/// the host's DNS for machines answers them with the machine's address.
pub const NAMES_PORT: u32 = 7352;
/// Where the host keeps those answers: a hosts file per LosOS boxes machine,
/// which libvirt's dnsmasq reads as it changes (libvirt.nix).
pub const HOSTS_DIR: &str = "/run/losos-boxes/hosts";
/// The ports the LosOS boxes machine passes on to a box for the other
/// machines: the front door's HTTP and HTTPS, where a box serves its admin
/// pages, its cloud and its Git.
pub const ROUTED_PORTS: [u16; 2] = [80, 443];
/// What a box announces.
pub const BOX_TYPE: &str = "_losos._tcp";
/// What a box from before `_losos._tcp` announces, among every other Avahi
/// machine.
pub const WORKSTATION_TYPE: &str = "_workstation._tcp";
/// mDNS's domain, the only one a box is on.
pub const DOMAIN: &str = "local";
/// Every entry this program writes starts with this, so it can find and
/// remove its own and nothing else.
pub const ENTRY_PREFIX: &str = "losos-box-";
