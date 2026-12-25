//! What `report.json` says of a run.

use std::collections::BTreeMap;

use app_windows_protocol::Welcome;
use serde::Serialize;

use super::Run;
use crate::stream;

#[derive(Serialize)]
pub(super) struct StepReport {
    pub(super) line: usize,
    pub(super) step: String,
    pub(super) ok: bool,
    pub(super) millis: u128,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) error: Option<String>,
}

#[derive(Serialize)]
struct Report<'a> {
    welcome: &'a Welcome,
    passed: bool,
    steps: Vec<StepReport>,
    windows: BTreeMap<u32, stream::WindowStats>,
    /// Key press to the picture showing it, in milliseconds.
    latency_ms: Option<Latency>,
    guest_errors: &'a [String],
}

#[derive(Serialize)]
struct Latency {
    samples: usize,
    median: f64,
    p90: f64,
    max: f64,
}

/// Writes the report into the output folder, and prints it.
pub(super) fn write(
    run: &Run,
    welcome: &Welcome,
    passed: bool,
    steps: Vec<StepReport>,
) -> Result<(), String> {
    let mut latency = run.latencies.clone();
    latency.sort_by(f64::total_cmp);
    let at = |q: f64| latency[((latency.len() - 1) as f64 * q).round() as usize];
    let report = Report {
        welcome,
        passed,
        steps,
        windows: run
            .stats
            .lock()
            .unwrap()
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect(),
        latency_ms: (!latency.is_empty()).then(|| Latency {
            samples: latency.len(),
            median: at(0.5),
            p90: at(0.9),
            max: *latency.last().unwrap(),
        }),
        guest_errors: &run.world.errors,
    };
    let json = serde_json::to_string_pretty(&report).unwrap();
    std::fs::write(run.out.join("report.json"), &json).map_err(|e| e.to_string())?;
    println!("{json}");
    Ok(())
}
