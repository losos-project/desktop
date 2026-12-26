//! What the desktop reports, and what goes with each.
//!
//! derisk asks for a report in three places: a window that stopped answering
//! the compositor's pings, a service in the failed state, and an action in an
//! app (Settings pairing a device, adding a user) that is still running long
//! after it should have finished. Each names the app or unit it is about, and
//! the report carries what says why: the unit's state and its journal, and
//! for a process that hangs, what each of its threads is waiting in.
//!
//! The window's title is not sent, only its app's ID: a title is often a
//! document's name or a page's, which is the person's, not the bug's.
use serde_json::Value;

mod build;
mod evidence;

pub use build::build;
pub use evidence::{Evidence, JOURNAL_LINES, Thread, Unit, gather, unit_of};

/// Something that went wrong on the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A window got no answer to the compositor's ping for `seconds`.
    NotResponding {
        /// The window's app ID: `org.gnome.Nautilus`.
        app: String,
        /// The client's process, when the compositor knew it.
        pid: Option<u32>,
        seconds: u64,
    },
    /// A unit entered the failed state.
    Failed {
        /// `foo.service`.
        unit: String,
        /// A user unit (`systemctl --user`) rather than a system one.
        user: bool,
    },
    /// An action in an app was still running after `seconds`.
    Stuck {
        /// The app's ID: `org.derisk.settings`.
        app: String,
        /// What the app said it was doing: `Pairing headphones`.
        action: String,
        seconds: u64,
        /// The process doing it, whose journal goes with the report.
        pid: Option<u32>,
    },
}

impl Problem {
    /// The problem a `report` request names in its `kind` and fields.
    ///
    /// # Errors
    /// If it has no kind that is known, or lacks a field that its kind needs.
    pub fn parse(request: &Value) -> Result<Self, String> {
        let text = |key: &str| {
            request[key]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| format!("a {} report needs `{key}`", request["kind"]))
        };
        let pid = request["pid"].as_u64().and_then(|p| u32::try_from(p).ok());
        let seconds = request["seconds"].as_u64().unwrap_or(0);
        match request["kind"].as_str() {
            Some("not_responding") => Ok(Self::NotResponding {
                app: text("app")?,
                pid,
                seconds,
            }),
            Some("failed") => Ok(Self::Failed {
                unit: text("unit")?,
                user: request["user"].as_bool().unwrap_or(true),
            }),
            Some("stuck") => Ok(Self::Stuck {
                app: text("app")?,
                action: text("action")?,
                seconds,
                pid,
            }),
            Some(other) => Err(format!("no such kind of report: {other}")),
            None => Err("a report needs a `kind`".to_owned()),
        }
    }
}
