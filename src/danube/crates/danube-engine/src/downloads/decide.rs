//! Who fetches a download, and under which name.

use std::cell::Cell;
use std::rc::Rc;

use losos_words::t;
use tracing::info;

use super::super::{later, runtime, Engine};
use super::{destination, file_name, next_download, Held, WebKitDownload};
use crate::notify::Card;
use danube_shared::{config, downloads::Job, Command, DownloadCommand};
use danube_webkit::Download;

impl Engine {
    /// Names `download`'s file and hands it to aria2, or returns where
    /// WebKit should save it itself.
    pub(super) fn decide_download(
        &mut self,
        download: &Download,
        suggested: &str,
    ) -> Option<WebKitDownload> {
        let origin = download.uri();
        // An extension that started the download may have named the file.
        let asked = runtime::with(self, |rt, _| rt.download_name(&origin)).flatten();
        let retry = self.downloads.webkit_only.remove(&origin);
        let id = retry.as_ref().map_or_else(next_download, |(id, _)| *id);
        let name = retry.as_ref().map(|(_, name)| name.clone()).or(asked);
        let path = destination(&self.downloads.dir, name.as_deref().unwrap_or(suggested));
        let uri = Some(download.response_uri())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| origin.clone());
        let aria2 = self.downloads.aria2.clone().filter(|_| {
            retry.is_none()
                && download.method().eq_ignore_ascii_case("GET")
                && (uri.starts_with("https://") || uri.starts_with("http://"))
        });
        // The name is taken now, with an empty file, so that a second
        // download of the same name started before aria2 writes this one
        // is given another.
        let reserved = aria2.is_some()
            && std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .is_ok();
        let name = file_name(&path.to_string_lossy());
        self.notifier.borrow_mut().show(
            id,
            Card {
                summary: name,
                body: t!("Starting").into(),
                progress: None,
                running: true,
            },
        );
        if !reserved {
            let cancelled = Rc::new(Cell::new(false));
            self.downloads.held.insert(
                id,
                Held::WebKit {
                    download: download.clone(),
                    cancelled: cancelled.clone(),
                },
            );
            return Some(WebKitDownload {
                id,
                path,
                cancelled,
            });
        }
        info!(id, host = %config::host(&uri), "aria2 takes a download");
        let job = Job {
            id,
            uri: uri.clone(),
            path: path.clone(),
            cookie: None,
            // What WebKit sent: a page's referrer policy is already in it,
            // so a download it would have sent none for gets none here.
            referer: download.request_header("Referer"),
            // The page's own.
            user_agent: self.settings.user_agent(),
        };
        let tab = download
            .web_view()
            .and_then(|view| self.tabs.iter().find(|t| t.page.is(&view)))
            .map(|t| t.id);
        self.downloads
            .held
            .insert(id, Held::Aria2 { origin, path, tab });
        self.session.cookies(&uri, move |cookies| {
            let cookie = (!cookies.is_empty()).then(|| {
                cookies
                    .iter()
                    .map(|(name, value)| format!("{name}={value}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            });
            later(Command::Download(DownloadCommand::Start(Job {
                cookie,
                ..job
            })));
        });
        None
    }
}
