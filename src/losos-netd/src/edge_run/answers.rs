//! What the host asks this thread over the control socket, as it stands.

use std::sync::Mutex;

use losos_netd::edge::Status;
use serde_json::Value;
use tracing::info;

/// What the host asks for over `losos-netd edge`: the status, and the
/// Tor gateway's file while schizo mode leaves through the edge.
pub struct Edge {
    pub(super) status: Mutex<Status>,
    pub(super) chain: Mutex<Option<Value>>,
}

impl Default for Edge {
    /// Nothing set up, which is also how the machine starts.
    fn default() -> Self {
        Edge {
            status: Mutex::new(Status {
                state: "none",
                ..Status::default()
            }),
            chain: Mutex::default(),
        }
    }
}

impl Edge {
    pub fn status_json(&self) -> String {
        serde_json::to_string(&*self.status.lock().unwrap()).unwrap_or_default()
    }

    pub fn chain_json(&self) -> Option<String> {
        self.chain
            .lock()
            .unwrap()
            .as_ref()
            .map(|v| serde_json::to_string(v).unwrap_or_default())
    }

    pub(super) fn set(&self, status: Status) {
        let mut now = self.status.lock().unwrap();
        if *now != status {
            info!(
                state = status.state,
                exit = ?status.exit,
                reason = ?status.reason,
                "edge"
            );
            *now = status;
        }
    }
}
