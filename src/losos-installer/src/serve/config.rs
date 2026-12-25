//! What the backend was started with, and what that lets it offer: where a
//! release comes from, where a failure is reported, and encryption.
use std::path::{Path, PathBuf};

use crate::encrypt;
use crate::install;
use crate::report::Target;

/// What the backend was started with.
#[derive(Debug, Clone)]
pub struct Config {
    pub name: String,
    pub repart_definitions: PathBuf,
    pub sysupdate_templates: PathBuf,
    pub esp: PathBuf,
    /// Where the ISO is mounted, so its disk is never offered.
    pub medium: String,
    pub work: PathBuf,
    pub source: Option<String>,
    /// [`install::Plan::index`].
    pub index: Option<String>,
    /// Where a release disk is mounted when one is attached
    /// ([`install::has_release`]).
    pub local_source: Option<PathBuf>,
    /// [`install::Plan::bios_boot`].
    pub bios_boot: Option<PathBuf>,
    /// The repository whose GitHub release of `release_version` an online
    /// install reads ([`install::Plan::release`]).
    pub release_repo: Option<String>,
    /// The version the ISO was built as.
    pub release_version: Option<String>,
    /// The cadence the ISO was built for; `nightly` when not given.
    pub release_channel: Option<String>,
    /// The repository failed installs are reported to, `owner/name`; the
    /// release's when not given.
    pub report_repo: Option<String>,
    /// The GitHub App reports are signed in with ([`Target::client_id`]).
    /// Without one, nothing is offered.
    pub report_client_id: Option<String>,
    /// [`Target::login`], `https://github.com` when not given.
    pub report_login: Option<String>,
    /// How root, /home and swap are made when root is encrypted. Without
    /// it, nothing is offered.
    pub encryption: Option<encrypt::Layout>,
    /// [`Target::api`], `https://api.github.com` when not given.
    pub report_api: Option<String>,
}

/// Where failed installs are reported, when the ISO says how.
#[must_use]
pub fn report_target(config: &Config) -> Option<Target> {
    Some(Target {
        repo: config
            .report_repo
            .clone()
            .or_else(|| config.release_repo.clone())?,
        client_id: config.report_client_id.clone()?,
        login: config
            .report_login
            .clone()
            .unwrap_or_else(|| "https://github.com".to_owned()),
        api: config
            .report_api
            .clone()
            .unwrap_or_else(|| "https://api.github.com".to_owned()),
    })
}

/// The GitHub release an install reads, when the ISO was told both halves.
#[must_use]
pub fn github(config: &Config) -> Option<install::GitHub> {
    Some(install::GitHub {
        repo: config.release_repo.clone()?,
        channel: config
            .release_channel
            .clone()
            .unwrap_or_else(|| "nightly".to_owned()),
        version: config.release_version.clone()?,
        // The name release files carry, which is the kernel's: x86_64.
        arch: std::env::consts::ARCH.to_owned(),
    })
}

/// The release to install from in place of the channel: an attached release
/// disk, when it holds one.
#[must_use]
pub fn release(config: &Config) -> Option<&Path> {
    config
        .local_source
        .as_deref()
        .filter(|dir| install::has_release(dir))
}

/// How root is encrypted, when this ISO and this PC can.
#[must_use]
pub fn encryption(config: &Config) -> Option<&encrypt::Layout> {
    config
        .encryption
        .as_ref()
        .filter(|_| encrypt::possible(Path::new("/sys"), Path::new("/dev")))
}
