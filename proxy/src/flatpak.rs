//! The Flatpak remote's images: the runtime and every app, in the two
//! GHCR packages the desktop's and derisk's flatpak workflows push.
//!
//! The remote is an OCI remote (`oci+https://…/flatpak/`) the proxy
//! serves at /flatpak/: an index built from these images' labels, and a
//! registry for their manifests and blobs by digest. The runtime keeps
//! Flathub's ID (org.freedesktop.Platform) at Flathub's version, patched
//! (tools/flatpak-runtime in desktop); the LosOS remote outranks
//! Flathub's, so that ID resolves here first.

//! Validation lives in [`crate::route`]: a request reaches an image
//! only by the digest the index named, and the plan carries the
//! repositories to ask, never a caller's.

/// One image of the remote: the GHCR repository it was pushed to, the
/// tag CI pushed it under (`<app>-x86_64`), and the architecture OCI
/// names it by, which is what flatpak asks the index for.
#[derive(Debug, PartialEq)]
pub struct FlatpakImage {
    pub repository: &'static str,
    pub tag: &'static str,
    pub arch: &'static str,
}

/// The name the index gives the registry: every image under one name,
/// since a request names a digest and the digest picks the image.
pub const FLATPAK_NAME: &str = "losos";

/// The repositories a manifest or blob by digest may live in, in the
/// order to ask: the desktop's package first (the runtime and Danube),
/// then derisk's (derisk and its core apps).
pub const FLATPAK_REPOSITORIES: &[&str] = &[
    "losos-project/losos-desktop/flatpak",
    "losos-project/derisk/flatpak",
];

const DESKTOP: &str = FLATPAK_REPOSITORIES[0];
const DERISK: &str = FLATPAK_REPOSITORIES[1];

/// The images the remote lists, in the order the index lists them.
pub const FLATPAK_IMAGES: &[FlatpakImage] = &[
    FlatpakImage {
        repository: DESKTOP,
        tag: "platform-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-shell-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-files-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-settings-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-editor-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-viewer-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-calculator-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-monitor-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-store-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-machines-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-android-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-windows-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-macos-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-ios-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-ipados-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-watchos-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-terminal-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DERISK,
        tag: "derisk-agent-x86_64",
        arch: "amd64",
    },
    FlatpakImage {
        repository: DESKTOP,
        tag: "losos-danube-x86_64",
        arch: "amd64",
    },
];
