//! A download's signals, and its notification while WebKit fetches it.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use losos_words::t;
use tracing::warn;

use super::super::{runtime, try_with};
use super::{destination, ended, file_name, next_download, WebKitDownload};
use crate::notify::{self, Card, Notifier};
use danube_webkit::Download;

/// Decides where a download goes, once WebKit has its response, and who
/// fetches it: aria2 (danube-shared) for a plain GET over HTTP(S), WebKit
/// for anything else (a POST's answer, a `blob:` or `data:` URL, a page of
/// an extension's own scheme) and for what aria2 could not fetch. Either
/// way the download shows a notification while it runs (notify.rs).
pub(crate) fn watch_download(download: &Download, dir: &Path, notifier: &Rc<RefCell<Notifier>>) {
    // Set once WebKit's own transfer is the one that runs, with how it is
    // stopped; aria2's leaves WebKit's cancelled and its signals unheard.
    let mine: Rc<RefCell<Option<WebKitDownload>>> = Rc::default();
    let dir = dir.to_path_buf();
    let decided = mine.clone();
    download.on_decide_destination(move |download, suggested| {
        let _ = std::fs::create_dir_all(&dir);
        match try_with(|e| e.decide_download(download, suggested)) {
            Some(Some(webkit)) => {
                download.set_destination(&webkit.path);
                *decided.borrow_mut() = Some(webkit);
            }
            // Handed to aria2: WebKit's transfer stops here, before any
            // of the file is written.
            Some(None) => download.cancel(),
            // The engine is busy inside a call that made WebKit ask, which
            // never happens for a page's own download: saved by WebKit, and
            // shown, but not in the engine's list to be cancelled from.
            None => {
                let path = destination(&dir, suggested);
                download.set_destination(&path);
                *decided.borrow_mut() = Some(WebKitDownload {
                    id: next_download(),
                    path,
                    cancelled: Rc::default(),
                });
            }
        }
        true
    });
    let (progress, notes) = (mine.clone(), notifier.clone());
    download.on_received(move |download| {
        let Some(webkit) = &*progress.borrow() else {
            return;
        };
        let total = download.content_length();
        notes.borrow_mut().show(
            webkit.id,
            Card {
                summary: file_name(&webkit.path.to_string_lossy()),
                body: notify::progress_body(download.received(), total, None, None),
                progress: notify::percent(download.received(), total),
                running: true,
            },
        );
    });
    let failure: Rc<RefCell<Option<String>>> = Rc::default();
    let failed = failure.clone();
    download.on_failed(move |_, message| *failed.borrow_mut() = Some(message));
    let notes = notifier.clone();
    download.on_finished(move |download| {
        let Some(WebKitDownload { id, cancelled, .. }) = mine.borrow_mut().take() else {
            return;
        };
        try_with(|e| e.downloads.held.remove(&id));
        let path = download.destination().unwrap_or_default();
        let name = file_name(&path);
        let body = match failure.borrow_mut().take() {
            _ if cancelled.get() => t!("Cancelled").to_owned(),
            Some(message) => {
                warn!(message, "a download failed");
                t!("Failed: %{message}", message)
            }
            None => {
                let uri = download.uri();
                try_with(|e| runtime::with(e, |rt, _| rt.download_finished(&uri, &path)));
                t!("Downloaded to Downloads").to_owned()
            }
        };
        notes.borrow_mut().show(id, ended(name, body));
    });
}
