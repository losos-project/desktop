//! The thread that puts each job to derisk: which of derisk's windows it is
//! about, then its menus or its place.

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::Receiver;
use serde_json::{json, Value};

use super::answers::request;
use super::Job;

/// The derisk window showing this app id: the focused one if any, then one
/// with the same title.
pub(super) fn find(state: &Value, app_id: &str, title: &str) -> Option<u64> {
    let windows = state["windows"].as_array()?;
    let ours = || windows.iter().filter(|w| w["app_id"] == app_id);
    ours()
        .find(|w| w["focused"] == true)
        .or_else(|| ours().find(|w| w["title"] == title))
        .and_then(|w| w["id"].as_u64())
}

/// derisk's id for the guest's `window`: the one it was found as before,
/// or the one `state` shows for its app id and title. A window derisk has
/// not mapped yet is not in its state; it will be once its first picture
/// is drawn, which takes seconds on a slow machine.
fn derisk_window(
    stream: &mut UnixStream,
    answers: &Receiver<Value>,
    windows: &Mutex<HashMap<u64, u32>>,
    (window, app_id, title): (u32, &str, &str),
) -> Result<Option<u64>, String> {
    let known = windows
        .lock()
        .unwrap()
        .iter()
        .find(|(_, w)| **w == window)
        .map(|(d, _)| *d);
    if known.is_some() {
        return Ok(known);
    }
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        let state = request(stream, answers, &json!({"method": "state"}))?;
        if let Some(found) = find(&state, app_id, title) {
            windows.lock().unwrap().insert(found, window);
            return Ok(Some(found));
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(None)
}

pub(super) fn send(
    mut stream: UnixStream,
    rx: &Receiver<Job>,
    answers: &Receiver<Value>,
    windows: &Mutex<HashMap<u64, u32>>,
) {
    while let Ok(first) = rx.recv() {
        // Only the newest menus matter when several came meanwhile; every
        // placement goes, in order.
        let mut jobs = vec![first];
        jobs.extend(rx.try_iter().take(255));
        let newest_menus = jobs.iter().rposition(|j| matches!(j, Job::Menus(_)));
        for (i, job) in jobs.into_iter().enumerate() {
            let (window, app_id, title) = match &job {
                Job::Menus(_) if Some(i) != newest_menus => continue,
                Job::Menus(r) => (r.window, r.app_id.clone(), r.title.clone()),
                Job::Place(p) => (p.window, p.app_id.clone(), p.title.clone()),
            };
            let found =
                match derisk_window(&mut stream, answers, windows, (window, &app_id, &title)) {
                    Ok(found) => found,
                    // One slow answer drops only this job, not the jobs
                    // that come after it.
                    Err(e) => {
                        eprintln!("app-windows: derisk: {e}");
                        continue;
                    }
                };
            let Some(derisk_window) = found else { continue };
            let (asked, what) = match job {
                Job::Menus(register) => (
                    json!({"method": "register_menu", "window": derisk_window, "menus": register.menus}),
                    "menus",
                ),
                Job::Place(place) => (
                    json!({"method": "dispatch", "actions": [{
                        "action": if place.tile { "tile" } else { "float" },
                        "window": derisk_window,
                    }]}),
                    if place.tile { "tiling" } else { "floating" },
                ),
            };
            if let Err(e) = request(&mut stream, answers, &asked) {
                eprintln!("app-windows: derisk refused {app_id}'s {what}: {e}");
            }
        }
    }
}
