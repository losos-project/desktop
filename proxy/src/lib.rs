//! The decisions behind the GHCR proxy, compiled to WebAssembly.
//!
//! The proxy (`serve.ts`) serves these from one host, all out of this
//! project's GitHub Container Registry namespace:
//!
//! * **A Nix binary cache.** `nix copy --to file://...` writes a narinfo and a
//!   NAR per store path; `tools/nix-cache-push` puts each pair in GHCR as one
//!   OCI artifact, `nix-cache:<store hash>`. Nix asks a cache for
//!   `/<hash>.narinfo` and then for whatever its `URL:` names, and this maps
//!   both onto that artifact. It serves paths CI uploads, alongside
//!   cache.nixos.org for stock nixpkgs packages.
//! * **systemd-sysupdate's update source.** CI pushes each release as an OCI
//!   artifact already (`images:<channel>-<version>-<arch>`), and also under
//!   the moving tag `<channel>-<arch>`. `/updates/<channel>/<arch>/<file>`
//!   serves a file of the newest one, `SHA256SUMS` included, which is all a
//!   `url-file` transfer asks of its source. That is the install side.
//! * **CI's build caches.** CI keeps its compiler caches in GHCR as
//!   artifacts split into parts, `losos-ccache:<arch>` for the overlay's
//!   patched GTK and Qt. `/build-cache/<name>/<arch>/<part>` serves one
//!   part, so CI rounds and any other builder fetch them here without a
//!   GHCR login, and with the same names CI pushes them under.
//! * **The ping count.** `POST /ping` says `PING` and carries a token, and is
//!   answered `PONG`. `POST /ping/tokens` signs tokens without seeing them, so
//!   the one that comes back says that a LosOS Desktop has it and not which.
//!   `GET /ping` answers with the totals, which the website shows. [`Token`]
//!   and [`Dates::counts`] are that half (`docs/pings.md`).
//!
//! What lives here is every decision the proxy makes: which request is which,
//! what is a valid name, which layer of a manifest answers it, and how a
//! narinfo is rewritten. The JavaScript around it only performs I/O, because
//! `fetch` is the one thing a module with no imports cannot do. So everything
//! that could let a crafted path reach something it should not is in code
//! that `cargo test` runs.
//!
//! `wasm/` is the crate that makes the module of these, and passes their
//! strings in and out.

mod dates;
mod names;
mod narinfo;
mod ping;
mod route;

pub use dates::Dates;
pub use narinfo::{narinfo, pick};
pub use ping::Token;
pub use route::{Kind, Route, plan, route};
