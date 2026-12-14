//! What every guest's app server has in common (docs/app-windows.md): who
//! may connect, what each connection asked for, and the messages that mean
//! the same on any guest. `macos-app-server` and `windows-app-server` each
//! implement [`Guest`] for what differs: listing and starting apps, tracking
//! and capturing windows, and posting input.
//!
//! Each connection has a thread that reads it and one that writes it, the
//! writer fed through a bounded channel. Control messages wait for room in
//! it; video does not, so a client that falls behind loses pictures, not
//! its windows' comings and goings, and gets a keyframe once it has caught
//! up ([`Hub::video`]).

pub mod files;

use std::collections::BTreeMap;
use std::io::{BufReader, BufWriter, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use app_windows_protocol::{
    self as protocol, AppInfo, ErrorMessage, Message, Video, Welcome, WindowInfo, WindowRef,
};
use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};

/// Room for messages waiting to be written to one connection: a few
/// seconds of pictures for a handful of windows.
const QUEUE: usize = 256;

/// How long a control message waits for a stuck connection before the
/// connection is given up on.
const STALL: Duration = Duration::from_secs(5);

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
    watching: AtomicBool,
    /// Whether a picture for this connection was dropped since its last
    /// keyframe, so the next one it gets must be a keyframe.
    behind: AtomicBool,
}

impl Session {
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Sends a message to this connection alone, waiting a while for room.
    pub fn reply(&self, message: &Message) {
        let _ = self.tx.send_timeout(message.encode(), STALL);
    }

    /// The same, for a thread that outlives the call that started it.
    pub fn sender(&self) -> impl Fn(&Message) + Send + 'static {
        let tx = self.tx.clone();
        move |message| {
            let _ = tx.send_timeout(message.encode(), STALL);
        }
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

    /// Whether any connection wants windows, without which nothing is
    /// captured at all.
    pub fn watched(&self) -> bool {
        self.sessions
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.watching.load(Ordering::Relaxed))
    }

    /// Sends a control message to every connection that watches windows.
    pub fn broadcast(&self, message: &Message) {
        let bytes = message.encode();
        let sessions: Vec<_> = self.sessions.lock().unwrap().clone();
        for session in sessions
            .iter()
            .filter(|s| s.watching.load(Ordering::Relaxed))
        {
            if session.tx.send_timeout(bytes.clone(), STALL).is_err() {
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
        for session in self.sessions.lock().unwrap().iter() {
            if !session.watching.load(Ordering::Relaxed) {
                continue;
            }
            if keyframe {
                session.behind.store(false, Ordering::Relaxed);
            } else if session.behind.load(Ordering::Relaxed) {
                continue;
            }
            match session.tx.try_send(bytes.clone()) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    session.behind.store(true, Ordering::Relaxed);
                    keyframe_flag.store(true, Ordering::Relaxed);
                }
                Err(TrySendError::Disconnected(_)) => {}
            }
        }
    }

    pub fn window(&self, id: u32) -> Option<Tracked> {
        self.windows.lock().unwrap().get(&id).cloned()
    }

    fn remove(&self, id: u64) {
        self.sessions.lock().unwrap().retain(|s| s.id != id);
    }
}

/// What differs between guests.
pub trait Guest: Send + Sync + 'static {
    /// What one connection keeps between its messages: where its pointer is,
    /// which keys it holds down.
    type Connection: Send;

    /// What this server is, for a host that gets the version wrong: "this
    /// Mac's app server".
    fn describe(&self) -> &'static str;
    /// Its answer to a host that is let in, with what is still missing.
    fn welcome(&self) -> Welcome;
    fn apps(&self) -> Vec<AppInfo>;
    fn launch(&self, id: &str) -> Result<(), String>;
    fn connect(&self) -> Self::Connection;
    /// A host went away; what it held down is let go.
    fn disconnect(&self, connection: &mut Self::Connection);
    /// Input and window management, which only a guest knows how to do:
    /// pointer, button, scroll, key, text, resize, close, focus and menu
    /// messages. Anything else the core has already handled.
    fn input(
        &self,
        hub: &Arc<Hub>,
        session: &Arc<Session>,
        connection: &mut Self::Connection,
        message: Message,
    );
    /// The clipboard's change count and text. The count only has to differ
    /// whenever the clipboard changed.
    fn clipboard(&self) -> (u64, Option<String>);
    fn set_clipboard(&self, text: &str);
    /// Where files a host sends go, and how one is opened once whole.
    fn downloads(&self) -> PathBuf;
    fn open_file(path: &Path) -> Result<(), String>;
}

/// The command line every server takes: where to listen and where its token
/// is. Anything else is left for the caller.
pub struct Options {
    pub listen: SocketAddr,
    pub token_file: PathBuf,
}

impl Options {
    pub fn parse(args: &[String], default_token_file: PathBuf) -> Result<Options, String> {
        let mut options = Options {
            listen: SocketAddr::from(([0, 0, 0, 0], protocol::DEFAULT_PORT)),
            token_file: default_token_file,
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().cloned().ok_or(format!("{arg} needs a value"));
            match arg.as_str() {
                "--listen" => {
                    options.listen = value()?.parse().map_err(|e| format!("--listen: {e}"))?;
                }
                "--token-file" => options.token_file = value()?.into(),
                other => return Err(format!("unknown argument {other}")),
            }
        }
        Ok(options)
    }

    /// The secret in the token file, which is all that stands between
    /// anyone who can reach the port and the guest's desktop.
    pub fn token(&self) -> Result<String, String> {
        match std::fs::read_to_string(&self.token_file) {
            Ok(t) if !t.trim().is_empty() => Ok(t.trim().to_owned()),
            Ok(_) | Err(_) => Err(format!(
                "no token in {}; the installer writes one",
                self.token_file.display()
            )),
        }
    }
}

/// Starts taking connections on `listener` and watching the clipboard, each
/// on threads of their own, and returns.
pub fn serve<G: Guest>(guest: &Arc<G>, hub: &Arc<Hub>, listener: TcpListener) {
    let watcher = (guest.clone(), hub.clone());
    thread::Builder::new()
        .name("clipboard".into())
        .spawn(move || watch_clipboard(&*watcher.0, &watcher.1))
        .expect("spawning the clipboard thread");
    let (guest, hub) = (guest.clone(), hub.clone());
    thread::Builder::new()
        .name("accept".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let (guest, hub) = (guest.clone(), hub.clone());
                        thread::spawn(move || connection(&guest, &hub, stream));
                    }
                    Err(e) => eprintln!("accepting: {e}"),
                }
            }
        })
        .expect("spawning the accept thread");
}

fn connection<G: Guest>(guest: &Arc<G>, hub: &Arc<Hub>, stream: TcpStream) {
    let peer = stream
        .peer_addr()
        .map(|a| a.to_string())
        .unwrap_or_default();
    let _ = stream.set_nodelay(true);
    let Ok(write_half) = stream.try_clone() else {
        return;
    };
    let (tx, rx) = bounded(QUEUE);
    let session = Arc::new(Session {
        id: hub.next_session.fetch_add(1, Ordering::Relaxed),
        tx,
        watching: AtomicBool::new(false),
        behind: AtomicBool::new(false),
    });
    let writer = thread::spawn(move || write_loop(write_half, rx));

    // Nobody gets as far as a session without the token.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(&stream);
    let welcomed = match protocol::read(&mut reader) {
        Ok(Message::Hello(hello)) if hello.version != protocol::VERSION => Err(format!(
            "{} speaks version {}, not {}",
            guest.describe(),
            protocol::VERSION,
            hello.version
        )),
        Ok(Message::Hello(hello)) if protocol::token_matches(&hello.token, &hub.token) => Ok(()),
        Ok(Message::Hello(_)) => Err("wrong token".to_owned()),
        Ok(_) => Err("expected hello".to_owned()),
        Err(e) => Err(format!("reading hello: {e}")),
    };
    if let Err(message) = welcomed {
        eprintln!("{peer}: {message}");
        session.error(message);
        drop(session);
        let _ = writer.join();
        return;
    }
    let _ = stream.set_read_timeout(None);
    session.reply(&Message::Welcome(guest.welcome()));
    hub.sessions.lock().unwrap().push(session.clone());
    eprintln!("{peer}: connected as {}", session.id);

    let mut state = Connection {
        guest: guest.connect(),
        incoming: files::Incoming::new(guest.downloads(), G::open_file),
    };
    loop {
        let message = match protocol::read(&mut reader) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("{peer}: {e}");
                break;
            }
        };
        handle(guest, hub, &session, &mut state, message);
    }
    guest.disconnect(&mut state.guest);
    hub.remove(session.id);
    drop(session);
    let _ = writer.join();
}

/// What one connection keeps between its messages.
struct Connection<C> {
    guest: C,
    incoming: files::Incoming,
}

fn handle<G: Guest>(
    guest: &Arc<G>,
    hub: &Arc<Hub>,
    session: &Arc<Session>,
    state: &mut Connection<G::Connection>,
    message: Message,
) {
    match message {
        Message::ListApps => session.reply(&Message::Apps(guest.apps())),
        Message::Launch(launch) => {
            if let Err(e) = guest.launch(&launch.id) {
                session.error(e);
            }
        }
        Message::Watch => {
            // Everything already open, as if it had just opened, each with
            // a keyframe coming so this connection can start decoding.
            let windows: Vec<Tracked> = hub.windows.lock().unwrap().values().cloned().collect();
            session.behind.store(true, Ordering::Relaxed);
            session.watching.store(true, Ordering::Relaxed);
            for w in windows {
                session.reply(&Message::WindowOpened(w.info.clone()));
                w.keyframe.store(true, Ordering::Relaxed);
            }
        }
        Message::Keyframe(WindowRef { window }) => {
            if let Some(w) = hub.window(window) {
                w.keyframe.store(true, Ordering::Relaxed);
            }
        }
        Message::Clipboard(c) => {
            // Remembered so the clipboard thread does not send it back.
            *hub.clipboard.lock().unwrap() = Some(c.text.clone());
            guest.set_clipboard(&c.text);
        }
        Message::FileStart(start) => {
            let name = start.name.clone();
            match state.incoming.start(start) {
                Ok(()) => eprintln!("connection {}: receiving {name}", session.id),
                Err(message) => session.error(message),
            }
        }
        Message::FileData(data) => {
            if let Err(message) = state.incoming.data(data) {
                session.error(message);
            }
        }
        Message::FileEnd(protocol::FileRef { file }) => match state.incoming.end(file) {
            Ok((saved, failed)) => {
                eprintln!(
                    "connection {}: saved {}{}",
                    session.id,
                    saved.path,
                    if saved.opened { " and opened it" } else { "" }
                );
                session.reply(&Message::FileSaved(saved));
                if let Some(message) = failed {
                    session.error(message);
                }
            }
            Err(message) => session.error(message),
        },
        Message::Pointer(_)
        | Message::Button(_)
        | Message::Scroll(_)
        | Message::Key(_)
        | Message::Text(_)
        | Message::Resize(_)
        | Message::Close(_)
        | Message::Focus(_)
        | Message::ActivateMenu(_) => guest.input(hub, session, &mut state.guest, message),
        other => eprintln!("connection {}: ignoring {other:?}", session.id),
    }
}

/// Sends the clipboard's text to watching connections whenever someone on
/// the guest copies something. Guests that have no notification for it
/// give a change count, which is read twice a second, as every clipboard
/// manager does.
fn watch_clipboard<G: Guest>(guest: &G, hub: &Hub) {
    let mut seen = guest.clipboard().0;
    loop {
        thread::sleep(Duration::from_millis(500));
        let (count, text) = guest.clipboard();
        if count == seen {
            continue;
        }
        seen = count;
        let Some(text) = text else { continue };
        let mut last = hub.clipboard.lock().unwrap();
        if last.as_deref() == Some(text.as_str()) {
            continue;
        }
        *last = Some(text.clone());
        drop(last);
        hub.broadcast(&Message::Clipboard(protocol::Clipboard { text }));
    }
}

fn write_loop(stream: TcpStream, rx: Receiver<Vec<u8>>) {
    let mut out = BufWriter::with_capacity(1 << 20, stream);
    while let Ok(bytes) = rx.recv() {
        if out.write_all(&bytes).is_err() {
            return;
        }
        // Flushing only once the queue is empty lets a burst of pictures
        // go out in few writes.
        if rx.is_empty() && out.flush().is_err() {
            return;
        }
    }
    let _ = out.flush();
}
