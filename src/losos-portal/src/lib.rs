//! The portal machine's wire format and what its pieces share
//! (docs/portal-machine.md).
//!
//! The dialogs of the desktop's portals (picking a file, saying yes to an
//! app, taking a screenshot, setting the wallpaper) run in sys-portal, a
//! machine of their own. Everywhere an app asks for one, on the host and in
//! every machine, xdg-desktop-portal's backend for those portals is
//! `losos-portal forward`, which hands each request to the host's relay.
//! The relay knows who asks from where the connection came in, starts the
//! portal machine when it is not running, and passes the request on to
//! `losos-portal serve` there, which asks the real backend, derisk's, on
//! the machine's session bus. Files go the other way: a file
//! picked for an app in a machine is copied into that machine by the relay,
//! which lets a machine read and write only the files the person picked for
//! it.
//!
//! Every connection carries frames: a big-endian `u32` length and that many
//! bytes. The first is a JSON [`Request`]; what follows depends on it.

pub mod agent;
pub mod asking;
mod body;
pub mod files;
pub mod forward;
pub mod grants;
mod person;
pub mod picture;
mod privileged;
pub mod question;
pub mod relay;
pub mod serve;
pub mod slots;
mod stream;
mod target;
mod uri;
pub mod windows;
mod wire;

pub use body::{response, response_body, result_uris, Body};
pub use person::Person;
pub use privileged::connect_privileged;
pub use uri::{path_from_uri, safe_name, uri_from_path};
pub use wire::{
    expect_frame, read_frame, read_json, receive_stream, send_stream, write_frame, write_json,
    Reply, Request, CLOSE, MAX_FRAME,
};

/// The relay's vsock port on the host, where machines reach it.
pub const RELAY_PORT: u32 = 7360;
/// Where the host's own apps reach the relay.
pub const RELAY_SOCKET: &str = "/run/losos-portal/relay.sock";
/// `losos-portal serve`'s vsock port in the portal machine.
pub const SERVE_PORT: u32 = 7361;
/// The portal machine's vsock address (modules/portal-machine.nix).
pub const PORTAL_CID: u32 = 4104;
/// The host's vsock address.
pub const HOST_CID: u32 = 2;
/// Ports only root can bind: the portal machine takes requests only from
/// one, so only the relay can ask it for anything.
pub const PRIVILEGED_PORTS: std::ops::RangeInclusive<u32> = 512..=1023;

/// The backend's name on a session bus, from `losos.portal`.
pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.losos";
/// The frontend's name on a session bus.
pub const FRONTEND: &str = "org.freedesktop.portal.Desktop";
/// Where every portal backend's interfaces live.
pub const PATH: &str = "/org/freedesktop/portal/desktop";
/// Each request's object, which the frontend can close.
pub const REQUEST: &str = "org.freedesktop.impl.portal.Request";

/// The portals whose dialogs are the portal machine's, and the backend there
/// that answers each. The rest (the theme, which apps run in the
/// background, screen sharing, printing, opening a file in an app) have no
/// dialog of their own or need the host, and stay with the host's or the
/// machine's own backends.
pub const PORTALS: &[(&str, &str)] = &[
    (
        "org.freedesktop.impl.portal.FileChooser",
        "org.freedesktop.impl.portal.desktop.derisk",
    ),
    (
        "org.freedesktop.impl.portal.Access",
        "org.freedesktop.impl.portal.desktop.derisk",
    ),
    (
        "org.freedesktop.impl.portal.Account",
        "org.freedesktop.impl.portal.desktop.derisk",
    ),
    (
        "org.freedesktop.impl.portal.Screenshot",
        "org.freedesktop.impl.portal.desktop.derisk",
    ),
    (
        "org.freedesktop.impl.portal.Wallpaper",
        "org.freedesktop.impl.portal.desktop.derisk",
    ),
];

/// The backend in the portal machine for `interface`, if it is one of
/// [`PORTALS`].
#[must_use]
pub fn backend(interface: &str) -> Option<&'static str> {
    PORTALS
        .iter()
        .find(|(i, _)| *i == interface)
        .map(|(_, backend)| *backend)
}

pub const ACCESS: &str = "org.freedesktop.impl.portal.Access";
pub const ACCOUNT: &str = "org.freedesktop.impl.portal.Account";
pub const FILE_CHOOSER: &str = "org.freedesktop.impl.portal.FileChooser";
pub const SCREENSHOT: &str = "org.freedesktop.impl.portal.Screenshot";
pub const WALLPAPER: &str = "org.freedesktop.impl.portal.Wallpaper";

#[cfg(test)]
mod tests;
