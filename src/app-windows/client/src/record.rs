//! A session with no screen: a script of what a person would do, run
//! against a guest, with every window's pictures saved and checked. CI runs
//! it on real Macs to test the whole path, from an app drawing on macOS to
//! a decoded picture here, and keeps the recording it makes, which
//! `replay` shows as windows on a desktop.
//!
//! One step per line; `#` starts a comment.
//!
//!     launch com.apple.TextEdit        start an app
//!     window com.apple.TextEdit [s]    wait for its window and its first picture
//!     keys Hello, Mac!                 type by key position, as a US keyboard would
//!     text héllo                       type text as it is
//!     key cmd+a                        a key with modifiers
//!     hold right 1500                  hold a key, repeating, for so many ms
//!     click 120 80 [right]            press and release at a point in the window
//!     drag 10 10 200 10                press, move and release
//!     scroll 0 200                     scroll by so many points
//!     shot name                        save the window's picture as name.png
//!     shot-popup name [s]              wait for a popup of its app and save it
//!     expect-change [s]                wait for a picture unlike the last shot
//!     resize 700 450                   ask for a size
//!     expect-size 700 450 [s]
//!     expect-title Untitled [s]
//!     expect-menus Format [s]          focus the window, wait for its menus
//!     menu Format > Font > Bold        pick a menu item by its labels
//!     clipboard some text              set the guest's clipboard
//!     expect-clipboard some text [s]
//!     latency 20                       time a key's round trip so many times
//!     expect-rate 20                   pictures per second during the last hold
//!     close                            close the window as its close button would
//!     expect-closed [s]
//!     run curl -o "$DOWNLOADS/x.dmg" URL  run a command here, as a person here would
//!     send $WORK/x.pkg [s]             hand a file to the guest, which opens it
//!     wait 500
//!
//! Everything goes in the output folder: the pictures, `report.json` with
//! each step's outcome and what the video cost, and `session.rec`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use app_windows_protocol::Message;
use crossbeam_channel::{bounded, Receiver};

use crate::frames::Frames;
use crate::link::{self, Link, Target};
use crate::stream::{self, Event, Stats};
use report::StepReport;
use world::World;

mod arguments;
mod keys;
mod report;
mod steps;
mod world;

struct Run {
    link: Link,
    events: Receiver<Event>,
    frames: Arc<Frames>,
    stats: Stats,
    world: World,
    out: PathBuf,
    /// The window steps act on.
    current: Option<u32>,
    /// A hash of the picture last saved, for `expect-change`.
    last_shot: Option<u64>,
    /// Pictures and time of the last `hold`, for `expect-rate`.
    last_hold: Option<(u64, Duration)>,
    latencies: Vec<f64>,
    files_sent: u32,
}

pub fn main(target: &Target, script: &Path, out: &Path, hardware: bool) -> Result<bool, String> {
    let script =
        std::fs::read_to_string(script).map_err(|e| format!("{}: {e}", script.display()))?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let (welcome, link, reader) = link::connect(target)?;
    eprintln!(
        "connected to {} ({}), video encoded in {}{}",
        welcome.name,
        welcome.system,
        welcome.encoder,
        if welcome.missing.is_empty() {
            String::new()
        } else {
            format!(", still to allow: {}", welcome.missing.join(", "))
        }
    );
    // The person's own: a session may hold what they typed and saw.
    let recording = {
        use std::os::unix::fs::OpenOptionsExt as _;
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(out.join("session.rec"))
            .map_err(|e| e.to_string())?
    };
    let (tx, events) = bounded(8192);
    let frames = Arc::new(Frames::default());
    let stats: Stats = Arc::default();
    {
        let (link, frames, stats) = (link.clone(), frames.clone(), stats.clone());
        let options = stream::Options {
            hardware,
            recording: Some(recording),
            every_picture: false,
        };
        thread::Builder::new()
            .name("read".into())
            .spawn(move || {
                stream::run(
                    reader,
                    link,
                    options,
                    frames,
                    stats,
                    Arc::new(move |e| drop(tx.send(e))),
                )
            })
            .map_err(|e| e.to_string())?;
    }
    // The app list first, so the recording carries it and `replay` puts
    // the apps in the app grid as `show` would.
    link.send(Message::ListApps);
    link.send(Message::Watch);
    let mut run = Run {
        link,
        events,
        frames,
        stats,
        world: World::default(),
        out: out.to_owned(),
        current: None,
        last_shot: None,
        last_hold: None,
        latencies: Vec::new(),
        files_sent: 0,
    };

    let mut steps = Vec::new();
    let mut passed = welcome.missing.is_empty();
    if !passed {
        eprintln!("not running the script: the guest cannot see or drive its windows yet");
    }
    for (number, line) in script.lines().enumerate() {
        let line = line.split(" #").next().unwrap_or_default().trim();
        if line.is_empty() || line.starts_with('#') || !passed {
            continue;
        }
        let started = Instant::now();
        let result = run.step(line);
        let millis = started.elapsed().as_millis();
        eprintln!(
            "{:>5} ms  {}  {line}",
            millis,
            if result.is_ok() { "ok  " } else { "FAIL" }
        );
        if let Err(e) = &result {
            eprintln!("          {e}");
            passed = false;
        }
        steps.push(StepReport {
            line: number + 1,
            step: line.to_owned(),
            ok: result.is_ok(),
            millis,
            error: result.err(),
        });
    }
    run.pump(Duration::from_millis(200), |_| false);
    report::write(&run, &welcome, passed, steps)?;
    Ok(passed)
}
