//! Downloads aria2 fetches: what its thread is asked, and what it says.

use losos_words::t;
use tracing::{info, warn};

use super::super::{runtime, Engine};
use super::{ended, file_name, Held};
use crate::notify::{self, Card};
use danube_shared::{
    downloads::{Request, Update},
    DownloadCommand,
};

impl Engine {
    pub(crate) fn download(&mut self, command: DownloadCommand) {
        match command {
            DownloadCommand::Start(job) => {
                match (&self.downloads.held.get(&job.id), &self.downloads.aria2) {
                    (Some(Held::Aria2 { .. }), Some(aria2)) => {
                        let _ = aria2.send(Request::Start(job));
                    }
                    // Gone already, or aria2's thread is: nothing fetches it.
                    _ => {
                        let _ = std::fs::remove_file(&job.path);
                    }
                }
            }
            DownloadCommand::Cancel(id) => match self.downloads.held.get(&id) {
                Some(Held::Aria2 { .. }) => {
                    if let Some(aria2) = &self.downloads.aria2 {
                        let _ = aria2.send(Request::Cancel(id));
                    }
                }
                Some(Held::WebKit {
                    download,
                    cancelled,
                }) => {
                    cancelled.set(true);
                    download.cancel();
                }
                None => {}
            },
            DownloadCommand::Update(update) => self.aria2_update(update),
        }
    }

    /// What aria2's thread said about one of its downloads.
    fn aria2_update(&mut self, update: Update) {
        let id = match &update {
            Update::Progress { id, .. }
            | Update::Done(id)
            | Update::Cancelled(id)
            | Update::Failed { id, .. } => *id,
        };
        let Some(Held::Aria2 { origin, path, tab }) = self.downloads.held.get(&id) else {
            return;
        };
        let (origin, path, tab) = (origin.clone(), path.clone(), *tab);
        let name = file_name(&path.to_string_lossy());
        let card = match update {
            Update::Progress {
                received,
                total,
                speed,
                connections,
                ..
            } => {
                let card = Card {
                    summary: name,
                    body: notify::progress_body(received, total, Some(speed), Some(connections)),
                    progress: notify::percent(received, total),
                    running: true,
                };
                return self.notifier.borrow_mut().show(id, card);
            }
            Update::Done(_) => {
                let path = path.to_string_lossy().into_owned();
                runtime::with(self, |rt, _| rt.download_finished(&origin, &path));
                ended(name, t!("Downloaded to Downloads").into())
            }
            Update::Cancelled(_) => ended(name, t!("Cancelled").into()),
            Update::Failed {
                retry: true,
                message,
                started,
                ..
            } => {
                // Nothing of it arrived: WebKit asks for it again, under
                // the same id and name, from the tab that asked first, so
                // that its cookies go with it (a download of the session's
                // own carries none). A download no tab started (an
                // extension's) is asked for by the session.
                info!(
                    id,
                    message, "aria2 could not fetch a download; WebKit tries"
                );
                if !started {
                    // aria2 cannot run at all: WebKit keeps the rest.
                    self.downloads.aria2 = None;
                }
                self.downloads.held.remove(&id);
                self.downloads
                    .webkit_only
                    .insert(origin.clone(), (id, name));
                match tab.and_then(|t| self.page(t)) {
                    Some(page) => drop(page.download_uri(&origin)),
                    None => drop(self.session.download_uri(&origin)),
                }
                return;
            }
            Update::Failed { message, .. } => {
                warn!(id, message, "a download failed");
                ended(name, t!("Failed: %{message}", message))
            }
        };
        self.downloads.held.remove(&id);
        self.notifier.borrow_mut().show(id, card);
    }
}
