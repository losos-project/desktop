//! The person, asked in the desktop's own dialog (`losos-asking`).

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use losos_asking::{Asker, Installations, Question};
use losos_words::t;
use tracing::{info, warn};
use zbus::blocking::Connection;

use crate::place::{Answer, Desk, Place};
use crate::store::Store;

/// The desk on the person's session bus.
#[derive(Clone)]
pub struct SessionDesk {
    asker: Asker,
    store: Store,
    installed: Arc<Installations>,
    /// Has a file by the name of each app that the desktop opened ahead of
    /// time and has not shown yet (docs/flatpak-apps.md).
    unseen: PathBuf,
}

impl SessionDesk {
    #[must_use]
    pub fn new(
        bus: Connection,
        backend: String,
        installed: Arc<Installations>,
        unseen: PathBuf,
    ) -> Self {
        Self {
            store: Store(bus.clone()),
            asker: Asker::new(bus, backend, "losos_folders"),
            installed,
            unseen,
        }
    }

    fn question(&self, place: &Place) -> Question {
        let app = place.app.as_str();
        let name = self
            .installed
            .name(&place.app)
            .unwrap_or_else(|| app.to_owned());
        let text = if place.read_only {
            t!("It can read every file in this folder.")
        } else {
            t!("It can read, change and delete every file in this folder.")
        };
        Question::new(
            t!(
                "Let %{name} open your %{folder} folder?",
                name,
                folder = place.folder
            ),
            text,
        )
        .from_app(app, app)
        .with_icon("folder")
    }
}

impl Desk for SessionDesk {
    fn kept(&self, place: &Place) -> Option<Answer> {
        self.store
            .row(&place.folder)
            .get(place.app.as_str())
            .copied()
    }

    fn ask(&self, place: &Place, is_over: &dyn Fn() -> bool) -> Option<Answer> {
        // Nobody opened it, so a question about it would come from nowhere.
        while self.unseen.join(place.app.as_str()).exists() {
            if is_over() {
                return None;
            }
            thread::sleep(Duration::from_millis(100));
        }
        info!(app = place.app.as_str(), folder = place.folder, "asking");
        let answer = self.asker.ask(&self.question(place), is_over)?;
        Some(match (answer, place.read_only) {
            (true, true) => Answer::Read,
            (true, false) => Answer::Everything,
            (false, _) => Answer::Nothing,
        })
    }

    fn keep(&self, place: &Place, answer: Answer) {
        if let Err(e) = self.store.keep(place, answer) {
            warn!(error = %e, "keeping an answer");
        }
    }
}
