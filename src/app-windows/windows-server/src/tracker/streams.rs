//! A picture stream for each window while someone watches.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use app_server_core::Hub;
use app_windows_protocol::WindowInfo;

use super::stream::Stream;

/// One window's thread and the flag that stops it.
struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// The streams running now.
pub struct Streams {
    running: HashMap<u32, Running>,
    /// When a stream last failed, so a window it cannot capture is not
    /// tried every tick.
    failed: HashMap<u32, Instant>,
}

impl Streams {
    pub fn new() -> Self {
        Streams {
            running: HashMap::new(),
            failed: HashMap::new(),
        }
    }

    /// Starts streams for windows that need one and stops the rest: none at
    /// all while nobody watches.
    pub fn follow(&mut self, hub: &Arc<Hub>, current: &BTreeMap<u32, (WindowInfo, u32)>) {
        let watched = hub.watched();
        self.running.retain(|id, s| {
            let gone = !watched || !current.contains_key(id);
            let dead = s.thread.as_ref().is_some_and(JoinHandle::is_finished);
            if dead && !gone {
                self.failed.insert(*id, Instant::now());
            }
            if gone || dead {
                s.stop();
            }
            !(gone || dead)
        });
        self.failed.retain(|id, _| current.contains_key(id));
        if !watched {
            return;
        }
        for id in current.keys() {
            let waiting = self
                .failed
                .get(id)
                .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
            if !self.running.contains_key(id) && !waiting {
                self.start(hub, *id);
            }
        }
    }

    fn start(&mut self, hub: &Arc<Hub>, id: u32) {
        let Some(tracked) = hub.window(id) else {
            return;
        };
        eprintln!(
            "window {id}: capturing {} \"{}\"",
            tracked.info.app, tracked.info.title
        );
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (hub, stop) = (hub.clone(), stop.clone());
            thread::Builder::new()
                .name(format!("window {id}"))
                .spawn(move || {
                    if let Err(e) = Stream::new(&hub, id, &tracked).run(&stop) {
                        eprintln!("window {id}: {e}");
                    }
                })
                .ok()
        };
        self.running.insert(id, Running { stop, thread });
    }
}
