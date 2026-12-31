//! The connections and the windows every thread of a server shares.

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::limit::Limit;
use crate::locked::Locked;
use app_windows_protocol::{ErrorMessage, Message, Video, WindowInfo};
use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};

/// A window the server knows about, as the guest's tracker last saw it.
#[derive(Clone)]
pub struct Tracked {
    pub info: WindowInfo,
    /// The process that owns it.
    pub pid: i32,
    /// Set to have the window's next picture be a keyframe.
    pub keyframe: Arc<AtomicBool>,
}

/// One connection.
pub struct Session {
    id: u64,
    tx: Sender<Vec<u8>>,
    pub(crate) watching: AtomicBool,
    /// Whether a picture for this connection was dropped since its last
    /// keyframe, so the next one it gets must be a keyframe.
    behind: AtomicBool,
}

impl Session {
    pub(crate) fn new(id: u64) -> (Arc<Session>, Receiver<Vec<u8>>) {
        let (tx, rx) = bounded(Limit::Queue.queue());
        let session = Session {
            id,
            tx,
            watching: AtomicBool::new(false),
            behind: AtomicBool::new(false),
        };
        (Arc::new(session), rx)
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// Starts a viewer's pictures on a keyframe.
    pub(crate) fn begin_watching(&self) {
        self.behind.store(true, Ordering::Relaxed);
        self.watching.store(true, Ordering::Relaxed);
    }

    /// Sends a message to this connection alone, waiting a while for room.
    pub fn reply(&self, message: &Message) {
        let _ = self.tx.send_timeout(message.encode(), Limit::Stall.wait());
    }

    /// The same, for a thread that outlives the call that started it.
    pub fn sender(&self) -> impl Fn(&Message) + Send + 'static {
        let tx = self.tx.clone();
        move |message| {
            let _ = tx.send_timeout(message.encode(), Limit::Stall.wait());
        }
    }

    /// Sends bytes that are no message, waiting for room as long as it takes.
    pub(crate) fn bytes(&self, bytes: Vec<u8>) -> io::Result<()> {
        self.tx
            .send(bytes)
            .map_err(|_| io::ErrorKind::BrokenPipe.into())
    }

    pub fn error(&self, message: String) {
        self.reply(&Message::Error(ErrorMessage { message }));
    }
}

/// What every thread shares: the connections and the windows.
pub struct Hub {
    token: String,
    sessions: Mutex<Vec<Arc<Session>>>,
    pub windows: Mutex<BTreeMap<u32, Tracked>>,
    /// The window a client last focused, which popups of its app belong to
    /// and which input raises first.
    pub focused: Mutex<Option<u32>>,
    /// The clipboard's text as last sent or received, so a change is sent
    /// once and a host's own text is not echoed back to it.
    clipboard: Mutex<Option<String>>,
    next_session: AtomicU64,
}

impl Hub {
    #[must_use]
    pub fn new(token: String) -> Self {
        Hub {
            token,
            sessions: Mutex::new(Vec::new()),
            windows: Mutex::new(BTreeMap::new()),
            focused: Mutex::new(None),
            clipboard: Mutex::new(None),
            next_session: AtomicU64::new(1),
        }
    }

    pub(crate) fn next_id(&self) -> u64 {
        self.next_session.fetch_add(1, Ordering::Relaxed)
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }

    /// Notes the clipboard's text; false when it was already the last.
    pub(crate) fn remember_clipboard(&self, text: &str) -> bool {
        let mut last = self.clipboard.locked();
        if last.as_deref() == Some(text) {
            return false;
        }
        *last = Some(text.to_owned());
        true
    }

    pub(crate) fn add(&self, session: Arc<Session>) {
        self.sessions.locked().push(session);
    }

    pub(crate) fn remove(&self, id: u64) {
        self.sessions.locked().retain(|s| s.id != id);
    }

    /// Whether any connection wants windows, without which nothing is
    /// captured at all.
    pub fn watched(&self) -> bool {
        self.sessions
            .locked()
            .iter()
            .any(|s| s.watching.load(Ordering::Relaxed))
    }

    /// Sends a control message to every connection that watches windows.
    pub fn broadcast(&self, message: &Message) {
        let bytes = message.encode();
        let sessions: Vec<_> = self.sessions.locked().clone();
        for session in sessions
            .iter()
            .filter(|s| s.watching.load(Ordering::Relaxed))
        {
            if session
                .tx
                .send_timeout(bytes.clone(), Limit::Stall.wait())
                .is_err()
            {
                eprintln!("connection {} stopped reading; letting it go", session.id);
                self.remove(session.id);
            }
        }
    }

    /// Hands a picture to every watching connection with room for it. A
    /// connection without room misses it, and since every picture after it
    /// depends on it, the window's next picture is made a keyframe.
    pub fn video(&self, video: Video, keyframe_flag: &AtomicBool) {
        let keyframe = video.keyframe;
        let bytes = Message::Video(video).encode();
        for session in self.sessions.locked().iter() {
            if !session.watching.load(Ordering::Relaxed) {
                continue;
            }
            if keyframe {
                session.behind.store(false, Ordering::Relaxed);
            } else if session.behind.load(Ordering::Relaxed) {
                continue;
            }
            match session.tx.try_send(bytes.clone()) {
                Ok(()) | Err(TrySendError::Disconnected(_)) => {}
                Err(TrySendError::Full(_)) => {
                    session.behind.store(true, Ordering::Relaxed);
                    keyframe_flag.store(true, Ordering::Relaxed);
                }
            }
        }
    }

    pub fn window(&self, id: u32) -> Option<Tracked> {
        self.windows.locked().get(&id).cloned()
    }
}
