//! The events the backend says of itself: `hello`, an install's steps, and
//! why something was refused or failed.
use serde_json::{Value, json};

use super::{Config, encryption, release, report_target};
use crate::choice::Choice;
use crate::install::Step;

#[must_use]
pub fn hello(config: &Config) -> Value {
    let mut hello = json!({"event": "hello", "name": config.name, "source": config.index.as_ref().or(config.source.as_ref())});
    if let Some(dir) = release(config) {
        hello["release"] = json!(dir.to_string_lossy());
    }
    if let Some(target) = report_target(config) {
        hello["report"] = json!(target.repo);
    }
    if encryption(config).is_some() {
        hello["encryption"] = json!(true);
    }
    if Choice::several(config) {
        hello["several_disks"] = json!(true);
    }
    if let Ok(text) = std::fs::read_to_string("/run/losos-installer/livepatch-offer.json")
        && let Ok(offer) = serde_json::from_str::<Value>(&text)
    {
        hello["livepatch"] = offer;
    }
    hello
}

#[must_use]
pub fn steps_event(steps: &[Step]) -> Value {
    let labels: Vec<&str> = steps.iter().map(|s| s.title()).collect();
    json!({"event": "steps", "labels": labels})
}

/// A `step` event, among an install's `steps`, with how far a download is
/// when `percent` has a reading from sysupdate's output.
#[must_use]
pub fn step_event(steps: &[Step], step: Step, fraction: Option<f32>) -> Value {
    let index = steps.iter().position(|s| *s == step).unwrap_or(0);
    json!({
        "event": "step",
        "index": index,
        "count": steps.len(),
        "label": step.title(),
        "fraction": fraction,
    })
}

pub(super) fn failed(message: impl Into<String>) -> Value {
    json!({"event": "failed", "message": message.into()})
}

/// Not `failed`: a report that could not be sent is no failed install.
pub(super) fn report_failed(message: impl Into<String>) -> Value {
    json!({"event": "report_failed", "message": message.into()})
}
