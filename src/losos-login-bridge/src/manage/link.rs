//! The box, as this computer asks it for jobs and reports on them.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    join::{Joined, Way},
    Error,
};

/// One job, as the box hands it out.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    pub id: String,
    pub name: String,
    pub payload: Value,
    #[serde(default)]
    pub timeout_secs: u64,
}

/// The way to the box: its own network only, where lososd answers.
pub(super) fn local(joined: &Joined) -> Option<Way> {
    joined
        .ways()
        .into_iter()
        .find(|w| matches!(w, Way::Local { .. }))
}

/// The box, as this computer reaches it with its token.
pub(super) struct BoxLink {
    pub(super) way: Way,
    pub(super) agent: ureq::Agent,
    pub(super) token: String,
}

impl BoxLink {
    fn post(&self, path: &str, body: &Value) -> Result<Option<Value>, Error> {
        let answer = self
            .agent
            .post(&format!("{}{path}", self.way.base()))
            .set("Authorization", &format!("Bearer {}", self.token))
            .send_json(body.clone())?;
        if answer.status() == 204 {
            return Ok(None);
        }
        Ok(Some(answer.into_json()?))
    }

    /// The next job, after the box waited a while for one.
    pub(super) fn claim(&self) -> Result<Option<Work>, Error> {
        match self.post("/api/directory/jobs/claim", &json!({}))? {
            None => Ok(None),
            Some(v) => serde_json::from_value(v)
                .map(Some)
                .map_err(|e| Error::new(format!("the box's job has the wrong shape: {e}"))),
        }
    }

    /// Sends `log` (and the end, with `state`); answers whether to stop.
    pub(super) fn report(&self, id: &str, log: &str, state: Option<&str>) -> bool {
        let mut body = json!({ "id": id, "log": log });
        if let Some(state) = state {
            body["state"] = json!(state);
        }
        match self.post("/api/directory/jobs/report", &body) {
            Ok(Some(answer)) => answer.get("stop").and_then(Value::as_bool) == Some(true),
            Ok(None) => false,
            Err(e) => {
                tracing::warn!("reporting on job {id}: {e}");
                false
            }
        }
    }
}
