//! aria2's word on a download, as an [`Update`].

use serde_json::Value;

use super::{DownloadId, Update};

/// What aria2 is asked about each download.
pub(super) const STATUS_KEYS: [&str; 7] = [
    "status",
    "totalLength",
    "completedLength",
    "downloadSpeed",
    "connections",
    "errorCode",
    "errorMessage",
];

pub(super) struct Status;

impl Status {
    /// aria2's `tellStatus` answer as an update; `None` while it is only
    /// waiting in aria2's queue or paused, which says nothing new.
    pub(super) fn read(id: DownloadId, status: &Value) -> Option<Update> {
        // aria2 writes every number as a decimal string.
        let number = |key: &str| {
            status[key]
                .as_str()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
        };
        let received = number("completedLength");
        match status["status"].as_str()? {
            "active" => Some(Update::Progress {
                id,
                received,
                total: Some(number("totalLength")).filter(|&t| t > 0),
                speed: number("downloadSpeed"),
                connections: u32::try_from(number("connections")).unwrap_or(u32::MAX),
            }),
            "complete" => Some(Update::Done(id)),
            "removed" => Some(Update::Cancelled(id)),
            "error" => Some(Update::Failed {
                id,
                retry: received == 0,
                started: true,
                message: status["errorMessage"]
                    .as_str()
                    .filter(|m| !m.is_empty())
                    .map_or_else(
                        || format!("aria2 error {}", number("errorCode")),
                        str::to_owned,
                    ),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn statuses_become_updates() {
        let active = json!({"status": "active", "totalLength": "1000", "completedLength": "250", "downloadSpeed": "50", "connections": "4"});
        assert_eq!(
            Status::read(7, &active),
            Some(Update::Progress {
                id: 7,
                received: 250,
                total: Some(1000),
                speed: 50,
                connections: 4
            })
        );
        let unknown_size = json!({"status": "active", "totalLength": "0", "completedLength": "9"});
        assert!(matches!(
            Status::read(1, &unknown_size),
            Some(Update::Progress { total: None, .. })
        ));
        assert_eq!(
            Status::read(1, &json!({"status": "complete"})),
            Some(Update::Done(1))
        );
        assert_eq!(Status::read(1, &json!({"status": "waiting"})), None);
        let failed = json!({"status": "error", "errorCode": "24", "errorMessage": "", "completedLength": "0"});
        assert_eq!(
            Status::read(2, &failed),
            Some(Update::Failed {
                id: 2,
                retry: true,
                started: true,
                message: "aria2 error 24".into()
            })
        );
    }
}
