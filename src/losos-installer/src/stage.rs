//! An online install's files, fetched with aria2 onto the disk being
//! installed before sysupdate reads them.
//!
//! aria2 splits each file over one connection per hardware thread, as many
//! as it allows to one server (16), so a server that caps each connection's
//! speed, as GitHub's release storage does, delivers the file that many
//! times faster than curl's one connection did. Each connection writes its
//! own range of the file wherever it is, so the file is only whole once all
//! of them are done: aria2 cannot hand it on to sysupdate as it arrives, the
//! way curl streamed it. The files have to be somewhere first, and the live
//! system's memory is not that place: a /usr is over 3 GiB, and the machine
//! may have 4 GiB in all.
//!
//! The disk being installed has the room. Until the installed system's first
//! boot creates root, `/home` and swap, everything after the /usr slots is
//! free, and those need 12 GiB of it, much more than a release takes. So the
//! files go into a scratch partition there ([`Scratch`]), which
//! [`crate::github::Mirror`] serves to sysupdate from 127.0.0.1, and it is
//! removed afterwards, leaving the free space first boot expects.
//!
//! Only what the transfers will read is fetched: a release also carries the
//! installer ISO, the disk image and the other architecture's files.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use crate::github::File;
use crate::install::{Event, command};

mod scratch;
mod wanted;

pub use scratch::{SCRATCH_LABEL, Scratch, partition_number, scratch_node, scratch_size};
pub use wanted::{source_patterns, version_of, wanted};

/// aria2 refuses more connections to one server than this
/// (`max-connection-per-server`).
pub const MAX_CONNECTIONS: usize = 16;

/// How many connections aria2 opens per file: one per hardware thread, as
/// `-x $(nproc)` would, within what aria2 accepts.
#[must_use]
pub fn connections() -> usize {
    thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, MAX_CONNECTIONS)
}

/// The channel's index on the documentation site as files: one line each,
/// the name, its size and the URLs of its parts (website/release-index.js).
#[must_use]
pub fn index_files(text: &str) -> BTreeMap<String, File> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let name = words.next()?.to_owned();
            let size = words.next()?.parse().ok()?;
            let urls: Vec<String> = words.map(str::to_owned).collect();
            (!urls.is_empty()).then_some((name, File { urls, size }))
        })
        .collect()
}

/// The name an asset at `url` is saved under: the last part of its path,
/// which is the asset's own name on GitHub.
#[must_use]
pub fn local_name(url: &str) -> &str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rsplit('/').next().unwrap_or(path)
}

/// aria2's input file for `files`, every part saved under its own name.
#[must_use]
pub fn aria2_input(files: &BTreeMap<String, File>) -> String {
    files
        .values()
        .flat_map(|file| &file.urls)
        .map(|url| format!("{url}\n  out={}\n", local_name(url)))
        .collect::<Vec<_>>()
        .concat()
}

/// A file fetched into the scratch partition: its parts, in order, and how
/// many bytes they make together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    pub paths: Vec<PathBuf>,
    pub size: u64,
}

/// Fetches `files` into `dir` with aria2, and returns where each one is.
/// `work` holds aria2's input file, which is not one of the files.
///
/// # Errors
/// When aria2 fails, or a file does not have the size it should.
pub fn fetch(
    files: &BTreeMap<String, File>,
    dir: &Path,
    work: &Path,
    events: &Sender<Event>,
) -> Result<BTreeMap<String, Staged>, String> {
    let input = work.join("aria2-input");
    fs::write(&input, aria2_input(files)).map_err(|e| format!("{}: {e}", input.display()))?;
    let n = connections().to_string();
    let _ = events.send(Event::Line(format!(
        "Downloading {} files over {n} connections each",
        files.len()
    )));
    command(
        "aria2c",
        &[
            "--input-file",
            &input.to_string_lossy(),
            "--dir",
            &dir.to_string_lossy(),
            // One file at a time, each over every connection: the page
            // shows one file's progress, as it does for sysupdate's.
            "--max-concurrent-downloads=1",
            "--max-connection-per-server",
            &n,
            "--split",
            &n,
            // The UKI is 100 MiB or so; aria2's default of 20 MiB would
            // fetch it over five connections at most.
            "--min-split-size=1M",
            // A connection that breaks off is opened again and goes on from
            // where it stopped, its range's bytes already on the disk.
            "--continue=true",
            "--max-tries=10",
            "--retry-wait=3",
            "--file-allocation=falloc",
            "--auto-file-renaming=false",
            "--allow-overwrite=true",
            // Progress lines only: "[#1a2b3c 1.2GiB/2.4GiB(50%) CN:16 …]",
            // whose percentage the page shows (serve/installing.rs). Notices print
            // GitHub's signed URLs, whose %3A would read as progress too.
            "--console-log-level=warn",
            "--summary-interval=0",
            "--download-result=hide",
            "--enable-color=false",
        ],
        false,
        events,
    )?;
    let mut staged = BTreeMap::new();
    for (name, file) in files {
        let paths: Vec<PathBuf> = file.urls.iter().map(|u| dir.join(local_name(u))).collect();
        let got: u64 = paths
            .iter()
            .map(|p| fs::metadata(p).map_or(0, |m| m.len()))
            .sum();
        if got != file.size {
            return Err(format!(
                "{name}: aria2 fetched {got} bytes of {}",
                file.size
            ));
        }
        staged.insert(
            name.clone(),
            Staged {
                paths,
                size: file.size,
            },
        );
    }
    Ok(staged)
}
