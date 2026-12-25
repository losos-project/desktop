//! The streams of all windows: started for new ones, stopped for closed ones,
//! none at all while nobody watches.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use app_server_core::Hub;
use app_windows_protocol::WindowKind;

use super::shareable::{display_of, shareable};
use super::stream::{start, stop, Stream};
use super::windows::Current;

/// How long a window ScreenCaptureKit did not offer waits before it is
/// asked about again.
const RETRY: Duration = Duration::from_millis(200);
const RETRY_MAX: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(super) struct Streams {
    running: HashMap<u32, Stream>,
    /// Windows ScreenCaptureKit did not offer, and when to ask again: it
    /// learns of a new window a moment after the window server does, and a
    /// menu is often asked about within that moment. One that stays
    /// unoffered, as every window does without Screen Recording, is asked
    /// about less and less often.
    unshareable: HashMap<u32, (Instant, Duration)>,
}

impl Streams {
    /// Has the streams match the windows there are now.
    pub(super) fn follow(&mut self, hub: &Arc<Hub>, current: &Current, watched: bool) {
        self.running.retain(|id, s| {
            let keep = watched && current.contains_key(id);
            if !keep {
                stop(s);
            }
            keep
        });
        self.unshareable.retain(|id, _| current.contains_key(id));
        if !watched {
            return;
        }
        let missing = self.missing(current);
        if !missing.is_empty() {
            self.start(hub, missing);
        }
        for (id, stream) in self.running.iter_mut() {
            stream.output.still();
            let Some((info, _)) = current.get(id) else {
                continue;
            };
            stream.fit(info);
        }
    }

    /// The windows without a stream whose turn it is to be asked about.
    fn missing(&self, current: &Current) -> Vec<u32> {
        current
            .keys()
            .filter(|id| {
                !self.running.contains_key(id)
                    && self
                        .unshareable
                        .get(id)
                        .is_none_or(|(at, wait)| at.elapsed() >= *wait)
            })
            .copied()
            .collect()
    }

    /// Starts a stream for each of these windows ScreenCaptureKit offers.
    fn start(&mut self, hub: &Arc<Hub>, missing: Vec<u32>) {
        let shareable = shareable();
        for id in missing {
            let Some(window) = shareable.windows.get(&id) else {
                // ScreenCaptureKit does not offer every window the
                // window server lists (without Screen Recording, none).
                if !self.unshareable.contains_key(&id) {
                    eprintln!("window {id}: not offered by ScreenCaptureKit yet");
                }
                self.ask_later(id);
                continue;
            };
            let Some(tracked) = hub.window(id) else {
                continue;
            };
            let display = match tracked.info.kind {
                WindowKind::Popup => display_of(&shareable.displays, &tracked.info),
                WindowKind::Normal => None,
            };
            match start(hub, window, display.as_deref(), &tracked) {
                Ok(stream) => {
                    eprintln!(
                        "window {id}: capturing {} at {}x{}{}",
                        tracked.info.app,
                        stream.width,
                        stream.height,
                        if display.is_some() {
                            ", cut from its display"
                        } else {
                            ""
                        }
                    );
                    self.running.insert(id, stream);
                }
                Err(e) => {
                    eprintln!("capturing window {id}: {e}");
                    self.ask_later(id);
                }
            }
        }
    }

    /// Waits twice as long as the last time before asking about a window.
    fn ask_later(&mut self, id: u32) {
        let wait = self
            .unshareable
            .get(&id)
            .map_or(RETRY, |(_, w)| (*w * 2).min(RETRY_MAX));
        self.unshareable.insert(id, (Instant::now(), wait));
    }
}
