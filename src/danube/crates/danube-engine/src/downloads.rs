//! The downloads under way: which program fetches each, aria2
//! (`danube_shared::downloads`) or WebKit, and what its file is called.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crossbeam_channel::Sender;

use crate::notify::Card;
use danube_shared::{
    downloads::{DownloadId, Request},
    TabId,
};
use danube_webkit::Download;

mod aria2;
mod decide;
mod watch;

pub(super) use watch::watch_download;

/// The downloads under way, by Danube's id for them.
pub(super) struct Downloads {
    pub(super) dir: PathBuf,
    pub(super) aria2: Option<Sender<Request>>,
    pub(super) held: HashMap<DownloadId, Held>,
    /// Addresses aria2 could not fetch, for WebKit to fetch itself under
    /// the same id and name when it starts the download again.
    pub(super) webkit_only: HashMap<String, (DownloadId, String)>,
}

pub(super) enum Held {
    /// aria2 has it, or will once its cookies are read. `origin` is the
    /// address the page or extension asked for, which the extensions know
    /// it by; `tab` the tab whose page asked, which WebKit asks again
    /// when aria2 cannot fetch it.
    Aria2 {
        origin: String,
        path: PathBuf,
        tab: Option<TabId>,
    },
    /// WebKit fetches it itself; `cancelled` tells its `failed` handler
    /// the person stopped it.
    WebKit {
        download: Download,
        cancelled: Rc<Cell<bool>>,
    },
}

thread_local! {
    /// Ids for downloads, which WebKit's download signals take even when
    /// the engine is busy.
    static NEXT_DOWNLOAD: Cell<DownloadId> = const { Cell::new(1) };
}

fn next_download() -> DownloadId {
    NEXT_DOWNLOAD.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// A download WebKit keeps: its id, where it goes, and its stop flag.
struct WebKitDownload {
    id: DownloadId,
    path: PathBuf,
    cancelled: Rc<Cell<bool>>,
}

/// The last card of a download.
fn ended(summary: String, body: String) -> Card {
    Card {
        summary,
        body,
        progress: None,
        running: false,
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// A file name for `suggested` in `dir` that is not taken: "name.ext",
/// then "name (1).ext", and so on, with anything that could leave the
/// directory taken out.
fn destination(dir: &Path, suggested: &str) -> PathBuf {
    let name: String = suggested
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let name = name.trim_start_matches('.').trim();
    let name = if name.is_empty() { "download" } else { name };
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    let mut path = dir.join(name);
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_never_overwrite_or_escape() {
        let dir = std::env::temp_dir().join(format!("danube-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(destination(&dir, "../../etc/passwd"), dir.join("passwd"));
        assert_eq!(destination(&dir, ".bashrc"), dir.join("bashrc"));
        std::fs::write(dir.join("a.pdf"), "").unwrap();
        assert_eq!(destination(&dir, "a.pdf"), dir.join("a (1).pdf"));
        assert_eq!(destination(&dir, ""), dir.join("download"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
