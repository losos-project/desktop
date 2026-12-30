//! What the install goes by: what build.rs compiled in, with the command
//! line's overrides, and the release that the source then offers.
use std::path::PathBuf;

use losos_windows_installer::release::{self, Arch, Release, Source};
use losos_windows_installer::{config, signature};
use miette::{IntoDiagnostic, Result, bail, miette};

use crate::ask;
use crate::options::{Options, USAGE};

/// Everything build.rs compiled in, with the command line's overrides.
pub(super) struct Settings {
    pub(super) arch: Arch,
    pub(super) keyring: Option<Vec<u8>>,
    pub(super) loader: Vec<u8>,
    pub(super) source: Source,
    pub(super) insecure_no_verify: bool,
}

pub(super) fn settings(o: &Options) -> Result<Settings> {
    let arch_name = config::ARCH.unwrap_or(std::env::consts::ARCH);
    let arch = Arch::named(arch_name).ok_or_else(|| miette!("no LosOS for {arch_name}"))?;
    let read = |p: &PathBuf| std::fs::read(p).into_diagnostic();
    let keyring = match &o.pubring {
        Some(p) => Some(read(p)?),
        None => config::PUBRING.map(<[u8]>::to_vec),
    };
    let loader = match &o.loader {
        Some(p) => read(p)?,
        None => config::LOADER
            .map(<[u8]>::to_vec)
            .ok_or_else(|| miette!(help = USAGE, "this build carries no Limine; pass --loader"))?,
    };
    let source = match (
        &o.release,
        &o.channel,
        config::UPDATE_URL,
        config::UPDATE_INDEX,
    ) {
        (Some(dir), _, _, _) => Source::Directory(dir.clone()),
        (None, Some(url), _, _) => Source::Channel(url.clone()),
        (None, None, Some(url), _) => Source::Channel(url.into()),
        (None, None, None, Some(url)) => Source::Index(url.into()),
        (None, None, None, None) => {
            bail!(
                help = USAGE,
                "this build has no channel; pass --channel or --release"
            );
        }
    };
    Ok(Settings {
        arch,
        keyring,
        loader,
        source,
        insecure_no_verify: o.insecure_no_verify,
    })
}

/// The newest release the source offers, with its manifest's signature
/// checked as sysupdate checks it.
pub(super) fn choose_release(s: &Settings, cache: &std::path::Path) -> Result<Release> {
    let (sums, signature) = s.source.manifest(cache)?;
    match &s.keyring {
        Some(keyring) => signature::verify_signature(&sums, &signature, keyring)?,
        // What is written to the disk and the boot chain is not taken on
        // the word of an unsigned manifest unless the person says so, and
        // says it again here.
        None if s.insecure_no_verify => {
            eprintln!("warning: this build has no GPG update key, so the release is not verified");
            if ask("Type insecure to install it anyway:")? != "insecure" {
                bail!("nothing was changed");
            }
        }
        None => {
            bail!(
                help = "Use an installer built with the GPG update key, or pass --insecure-no-verify to install without checking.",
                "this build has no GPG update key, so the release cannot be verified"
            );
        }
    }
    release::newest(&String::from_utf8_lossy(&sums), config::IMAGE_ID, &s.arch)
}
