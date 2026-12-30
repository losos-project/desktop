//! The desktop's permission store, which keeps what the person said.

use std::collections::HashMap;

use tracing::warn;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

use crate::answers::Answers;
use crate::place::{Answer, Place};

/// The table: a row for each folder, and in it a `yes`, a `read` or a `no`
/// for each app.
const TABLE: &str = "losos-folders";
const NAME: &str = "org.freedesktop.impl.portal.PermissionStore";
const PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";

type Permissions = HashMap<String, Vec<String>>;

#[derive(Clone)]
pub struct Store(pub Connection);

impl Store {
    fn proxy(&self) -> zbus::Result<Proxy<'static>> {
        Proxy::new(&self.0, NAME, PATH, NAME)
    }

    /// Hears what is changed in the store from elsewhere, such as
    /// `flatpak permission-reset`, for as long as the bus is there.
    ///
    /// # Errors
    /// If the bus cannot be listened on.
    pub fn follow(&self, answers: &Answers) -> zbus::Result<()> {
        for signal in self.proxy()?.receive_signal("Changed")? {
            let body = signal.body();
            let changed: Result<(String, String, bool, OwnedValue, Permissions), _> =
                body.deserialize();
            match changed {
                // What the store says now, which can be newer than the signal.
                Ok((table, folder, ..)) if table == TABLE => {
                    answers.replace(&folder, &self.row(&folder));
                }
                Ok(_) => {}
                Err(e) => warn!(error = %e, "the permission store's signal"),
            }
        }
        Ok(())
    }

    /// Every app's answer for `folder`. The store has no row for it before
    /// the first one.
    pub(crate) fn row(&self, folder: &str) -> HashMap<String, Answer> {
        let row = |store: Proxy| store.call("Lookup", &(TABLE, folder));
        let (said, _): (Permissions, OwnedValue) = self
            .proxy()
            .and_then(row)
            .unwrap_or_else(|_| (HashMap::new(), false.into()));
        let answer = |words: &[String]| match words.first()?.as_str() {
            "yes" => Some(Answer::Everything),
            "read" => Some(Answer::Read),
            "no" => Some(Answer::Nothing),
            _ => None,
        };
        said.into_iter()
            .filter_map(|(app, words)| Some((app, answer(&words)?)))
            .collect()
    }

    /// Writes down what the person said.
    ///
    /// # Errors
    /// If the store does not take it.
    pub fn keep(&self, place: &Place, answer: Answer) -> zbus::Result<()> {
        let said = [match answer {
            Answer::Everything => "yes",
            Answer::Read => "read",
            Answer::Nothing => "no",
        }];
        let row = (
            TABLE,
            true,
            place.folder.as_str(),
            place.app.as_str(),
            said.as_slice(),
        );
        self.proxy()?.call("SetPermission", &row)
    }
}
