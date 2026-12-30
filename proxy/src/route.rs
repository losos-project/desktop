//! Which request is which: a path to the artifact and layer that answer it.

use crate::flatpak::{FLATPAK_IMAGES, FLATPAK_NAME, FLATPAK_REPOSITORIES, FlatpakImage};
use crate::names::{
    ARCH, is_cache_part, is_channel, is_digest, is_nar_file, is_release_file, is_store_hash,
};

/// What a request maps to.
#[derive(Debug, PartialEq)]
pub enum Route {
    /// A fixed answer: content type and body.
    Static(&'static str, &'static str),
    /// One layer of one OCI artifact in the namespace.
    Layer {
        /// Repository under the namespace, e.g. `nix-cache`.
        repository: &'static str,
        /// Tag of the artifact.
        tag: String,
        /// `org.opencontainers.image.title` of the layer that answers.
        title: String,
        /// How the layer's bytes reach the client.
        kind: Kind,
    },
    /// The Flatpak remote's index, built by the host from these images'
    /// labels (`flatpak.rs`).
    FlatpakIndex(&'static [FlatpakImage]),
    /// A manifest or blob of one of the index's images, by digest, in
    /// either of the remote's GHCR repositories.
    Registry {
        /// `manifests` or `blobs`.
        what: &'static str,
        /// `sha256:` and 64 hex digits.
        digest: String,
    },
    /// Nothing here; the reason goes in the 404's body.
    Missing(&'static str),
}

/// The build caches `/build-cache/` serves: the name in the path and the
/// repository under the namespace CI pushes it to.
const BUILD_CACHES: &[(&str, &str)] = &[("losos", "losos-ccache")];

/// How a layer is served.
#[derive(Debug, PartialEq)]
pub enum Kind {
    /// Fetched and rewritten by [`narinfo`](crate::narinfo()), because its `URL:` must point back
    /// here. A narinfo is a few hundred bytes.
    Narinfo,
    /// Redirected to GHCR's signed blob URL, so a NAR or a disk image is never
    /// streamed through the proxy.
    Redirect,
    /// Fetched and passed through byte for byte, for a small file whose client
    /// may not follow a redirect off the host it was pointed at. Bytes rather
    /// than text because `SHA256SUMS.gpg` is a binary `OpenPGP` signature, which
    /// a decode to UTF-8 and back would corrupt.
    Inline,
}

/// What `/nix-cache-info` says. Priority 30 puts it ahead of a default
/// cache.nixos.org (40) on a machine that has both configured.
const CACHE_INFO: &str = "StoreDir: /nix/store\nWantMassQuery: 1\nPriority: 30\n";

/// Map a request path to what answers it.
///
/// The path is taken as the client sent it, after the proxy has stripped any
/// query. Percent-escapes are not decoded: no valid name contains one, so a
/// path that has any is simply not found.
#[must_use]
pub fn route(path: &str) -> Route {
    let path = path.strip_prefix('/').unwrap_or(path);
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["nix-cache-info"] => Route::Static("text/x-nix-cache-info", CACHE_INFO),
        [file] if file.ends_with(".narinfo") => {
            let hash = file.trim_end_matches(".narinfo");
            if !is_store_hash(hash) {
                return Route::Missing("not a store path hash");
            }
            Route::Layer {
                repository: "nix-cache",
                tag: hash.into(),
                title: (*file).into(),
                kind: Kind::Narinfo,
            }
        }
        ["nar", hash, file] => {
            if !is_store_hash(hash) || !is_nar_file(file) {
                return Route::Missing("not a NAR this cache serves");
            }
            Route::Layer {
                repository: "nix-cache",
                tag: (*hash).into(),
                title: (*file).into(),
                kind: Kind::Redirect,
            }
        }
        ["updates", channel, arch, file] => {
            if !is_channel(channel) || *arch != ARCH || !is_release_file(file) {
                return Route::Missing("not a release file");
            }
            // sysupdate reads SHA256SUMS (and its signature) itself and follows
            // no redirect it did not expect; the images are what is large.
            let kind = if file.starts_with("SHA256SUMS") {
                Kind::Inline
            } else {
                Kind::Redirect
            };
            Route::Layer {
                repository: "images",
                tag: format!("{channel}-{arch}"),
                title: (*file).into(),
                kind,
            }
        }
        ["build-cache", name, arch, file] => {
            let Some((_, repository)) = BUILD_CACHES.iter().find(|(n, _)| n == name) else {
                return Route::Missing("not a build cache");
            };
            if *arch != ARCH || !is_cache_part(file) {
                return Route::Missing("not a part of a build cache");
            }
            // Parts are up to 4 GB, so they never pass through the proxy.
            Route::Layer {
                repository,
                tag: (*arch).into(),
                title: (*file).into(),
                kind: Kind::Redirect,
            }
        }
        ["flatpak", "index", "static"] => Route::FlatpakIndex(FLATPAK_IMAGES),
        [
            "flatpak",
            "v2",
            name,
            what @ ("manifests" | "blobs"),
            digest,
        ] => {
            if *name != FLATPAK_NAME || !is_digest(digest) {
                return Route::Missing("not an image of this remote");
            }
            Route::Registry {
                what: if *what == "manifests" {
                    "manifests"
                } else {
                    "blobs"
                },
                digest: (*digest).into(),
            }
        }
        _ => Route::Missing("unknown path"),
    }
}

/// Render a [`Route`] as the one-line plan the host reads.
///
/// `static <content-type>\n<body>`, `layer <repository> <tag> <title> <kind>`,
/// `flatpak-index <name> <repository>:<tag>:<arch>...`,
/// `registry <what> <digest> <repository,...>` or `missing <reason>`.
/// Every field of a plan was validated above and contains no space.
#[must_use]
pub fn plan(path: &str) -> String {
    match route(path) {
        Route::Static(content_type, body) => format!("static {content_type}\n{body}"),
        Route::Layer {
            repository,
            tag,
            title,
            kind,
        } => {
            let kind = match kind {
                Kind::Narinfo => "narinfo",
                Kind::Redirect => "redirect",
                Kind::Inline => "inline",
            };
            format!("layer {repository} {tag} {title} {kind}")
        }
        Route::FlatpakIndex(images) => format!(
            "flatpak-index {FLATPAK_NAME} {}",
            images
                .iter()
                .map(|i| format!("{}:{}:{}", i.repository, i.tag, i.arch))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        Route::Registry { what, digest } => {
            format!(
                "registry {what} {digest} {}",
                FLATPAK_REPOSITORIES.join(",")
            )
        }
        Route::Missing(reason) => format!("missing {reason}"),
    }
}

#[cfg(test)]
mod tests;
