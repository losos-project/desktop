//! Installing straight from the GitHub release the ISO was built for.
//!
//! CI publishes each version as a GitHub release (docs/releases.md): every
//! file of both architectures, each architecture's manifest as
//! `SHA256SUMS-<arch>` with its signature beside it, and a file of 2 GiB or
//! more as `<file>.part-00`, `.part-01` and on, since GitHub refuses larger
//! assets. systemd-sysupdate can read none of that as a channel: it wants a
//! `SHA256SUMS` and whole files under one URL.
//!
//! So the installer serves the release to it from 127.0.0.1 ([`Mirror`]).
//! `SHA256SUMS` and its signature are this architecture's, and a file asked
//! for by its own name is its parts one after the other, which aria2 has
//! fetched onto the disk being installed first ([`crate::stage`]). sysupdate
//! then checks the signature and every file's hash itself, exactly as it
//! does for the channel, and downloads into the slots as an update would.
//!
//! The release is found by its tag, which CI makes from the cadence the ISO
//! was built for and its version (`20261010.175322` is
//! `nightly-20261010T1753` for a nightly, `weekly-20261010T1753` for a
//! weekly). Releases of two cadences can share a version, but not their
//! files: the cadence a system follows is part of /usr.
use std::collections::BTreeMap;
use std::sync::mpsc::Sender;

use serde_json::Value;

use crate::install::{Event, command};

mod mirror;

pub use mirror::Mirror;

/// Where GitHub's REST API answers.
const API: &str = "https://api.github.com";

/// One file of a release, as GitHub lists its assets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// A published release and what it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

/// The tag CI gives the `channel` release of `version`, or `None` when the
/// version is not one CI writes (`<YYYYMMDD>.<HHMMSS>`).
pub fn release_tag(channel: &str, version: &str) -> Option<String> {
    let (date, time) = version.split_once('.')?;
    let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    (digits(date, 8) && digits(time, 6)).then(|| format!("{channel}-{date}T{}", &time[..4]))
}

/// A release as the API describes it in JSON, or `None` for a draft or
/// anything without a tag.
pub fn parse_release(json: &Value) -> Option<Release> {
    if json["draft"].as_bool() == Some(true) {
        return None;
    }
    let assets = json["assets"]
        .as_array()?
        .iter()
        .filter_map(|asset| {
            Some(Asset {
                name: asset["name"].as_str()?.to_owned(),
                url: asset["browser_download_url"].as_str()?.to_owned(),
                size: asset["size"].as_u64()?,
            })
        })
        .collect();
    Some(Release {
        tag: json["tag_name"].as_str()?.to_owned(),
        prerelease: json["prerelease"].as_bool().unwrap_or(false),
        assets,
    })
}

/// Whether `release` is `version`'s, for `arch`: its manifest is there, and
/// so is a file named for the version and architecture.
pub fn carries(release: &Release, version: &str, arch: &str) -> bool {
    let manifest = format!("SHA256SUMS-{arch}");
    let named = format!("_{version}_{arch}");
    release.assets.iter().any(|a| a.name == manifest)
        && release.assets.iter().any(|a| a.name.contains(&named))
}

/// The API's answer at `path` as JSON.
fn api(path: &str, events: &Sender<Event>) -> Result<Value, String> {
    let body = command(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--retry",
            "3",
            "--header",
            "Accept: application/vnd.github+json",
            &format!("{API}{path}"),
        ],
        true,
        events,
    )?;
    serde_json::from_str(&body).map_err(|e| format!("GitHub's answer for {path}: {e}"))
}

/// Finds the `channel` release of `version` for `arch` in `repo`
/// (`owner/name`).
///
/// pick looked through the newest hundred releases for a tag someone chose
/// by hand before the nightly. Every release is now tagged by CI from its
/// cadence and version, so its tag is known and asked for directly.
pub fn find(
    repo: &str,
    channel: &str,
    version: &str,
    arch: &str,
    events: &Sender<Event>,
) -> Result<Release, String> {
    let tag = release_tag(channel, version)
        .ok_or_else(|| format!("{version} is not a version CI tags releases with"))?;
    api(&format!("/repos/{repo}/releases/tags/{tag}"), events)
        .ok()
        .as_ref()
        .and_then(parse_release)
        .filter(|r| carries(r, version, arch))
        .ok_or_else(|| format!("{repo} has no {channel} release of {version} for {arch}"))
}

/// What the mirror answers for one name: the asset URLs to stream in order,
/// and how many bytes they make together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub urls: Vec<String>,
    pub size: u64,
}

/// The names sysupdate asks for, mapped onto `release`'s assets for `arch`.
/// `SHA256SUMS` and its signatures are the architecture's; a file split
/// into parts answers under its own name, its parts in order.
pub fn files(release: &Release, arch: &str) -> BTreeMap<String, File> {
    let manifest = format!("SHA256SUMS-{arch}");
    let mut parts: BTreeMap<String, Vec<&Asset>> = BTreeMap::new();
    for asset in &release.assets {
        let name = if let Some(signature) = asset.name.strip_prefix(&manifest) {
            // The manifest itself, or with .gpg or .sig one of its signatures.
            format!("SHA256SUMS{signature}")
        } else if asset.name.starts_with("SHA256SUMS") {
            // The other architecture's.
            continue;
        } else {
            match asset.name.rsplit_once(".part-") {
                Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                    base.to_owned()
                }
                _ => asset.name.clone(),
            }
        };
        parts.entry(name).or_default().push(asset);
    }
    parts
        .into_iter()
        .map(|(name, mut assets)| {
            // `.part-00` before `.part-01`; same width, so text order is number
            // order.
            assets.sort_by(|a, b| a.name.cmp(&b.name));
            let file = File {
                urls: assets.iter().map(|a| a.url.clone()).collect(),
                size: assets.iter().map(|a| a.size).sum(),
            };
            (name, file)
        })
        .collect()
}
