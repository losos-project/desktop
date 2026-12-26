//! Events of the page's protocol that need no state (`crate::serve`).
use serde_json::{Value, json};

use crate::disks::Disk;
use crate::report::{self, Target};

/// The last percentage in a line of systemd-pull's or sysupdate's output,
/// as a fraction: "Got 45% of https://…" is 0.45. Each file sysupdate
/// fetches counts from 0 to 100 again; the page shows the current one.
pub fn percent(line: &str) -> Option<f32> {
    let end = line.rfind('%')?;
    let digits: String = line[..end]
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let value: f32 = digits.parse().ok()?;
    (value <= 100.0).then_some(value / 100.0)
}

/// The `report` event: what would be sent, to be shown before it is.
#[must_use]
pub fn report_event(target: &Target, report: &report::Report) -> Value {
    json!({
        "event": "report",
        "repository": target.repo,
        "title": report.title,
        "body": report.body,
    })
}

#[must_use]
pub fn disks_event(disks: &[Disk]) -> Value {
    let disks: Vec<Value> = disks
        .iter()
        .map(|d| {
            json!({
                "path": d.path.to_string_lossy(),
                "name": d.name,
                "model": d.model,
                "size": d.size,
                "removable": d.removable,
                "seq": d.seq,
            })
        })
        .collect();
    json!({"event": "disks", "disks": disks})
}
