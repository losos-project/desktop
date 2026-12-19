//! macOS's side of the app server: what differs from any guest's. The
//! connections, the token and the messages every guest answers the same way
//! are `app-server-core`'s; this is how macOS lists and starts apps, tracks
//! and captures windows, and takes input.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::thread;

use app_server_core::{serve, Guest, Hub, Options, Session, Tracked};
use app_windows_protocol::{self as protocol, AppInfo, Message, Welcome, WindowRef};

use crate::{apps, ax, capture, input};

/// The windows whose menus are being read, one reading each.
fn reading() -> &'static std::sync::Mutex<std::collections::BTreeSet<u32>> {
    static READING: std::sync::Mutex<std::collections::BTreeSet<u32>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    &READING
}

struct Mac;

/// What one connection keeps between its messages.
struct Held {
    pointer: input::PointerState,
    keyboard: input::Keyboard,
}

impl Guest for Mac {
    type Connection = Held;

    fn describe(&self) -> &'static str {
        "this Mac's app server"
    }

    fn welcome(&self) -> Welcome {
        Welcome {
            version: protocol::VERSION,
            name: apps::computer_name(),
            system: apps::system_version(),
            missing: input::missing_permissions(),
            encoder: capture::encoder_kind().to_owned(),
        }
    }

    fn apps(&self) -> Vec<AppInfo> {
        apps::installed()
    }

    fn launch(&self, id: &str) -> Result<(), String> {
        apps::launch(id)
    }

    fn connect(&self) -> Held {
        Held {
            pointer: input::PointerState::default(),
            keyboard: input::Keyboard::default(),
        }
    }

    fn disconnect(&self, held: &mut Held) {
        // Keys a host that went away was holding would stay down on the Mac.
        held.keyboard.release_all();
    }

    fn input(&self, hub: &Arc<Hub>, session: &Arc<Session>, held: &mut Held, message: Message) {
        let Held { pointer, keyboard } = held;
        match message {
            Message::Pointer(p) => {
                if let Some(w) = hub.window(p.window) {
                    pointer.moved(&w, p.x, p.y);
                }
            }
            Message::Button(b) => {
                if let Some(w) = hub.window(b.window) {
                    if b.pressed {
                        raise_if_needed(hub, &w);
                    }
                    pointer.button(&w, b.button, b.pressed, b.x, b.y);
                }
            }
            Message::Scroll(s) => {
                if let Some(w) = hub.window(s.window) {
                    pointer.scroll(&w, s.x, s.y, s.dx, s.dy);
                }
            }
            Message::Key(k) => {
                if let Some(w) = hub.window(k.window) {
                    raise_if_needed(hub, &w);
                }
                keyboard.key(k.code, k.pressed, k.modifiers, k.text.as_deref());
            }
            Message::Text(t) => {
                if let Some(w) = hub.window(t.window) {
                    raise_if_needed(hub, &w);
                }
                input::text(&t.text);
            }
            Message::Resize(r) => {
                if let Some(w) = hub.window(r.window) {
                    ax::resize(w.pid, r.window, r.width, r.height);
                }
            }
            Message::Close(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    match w.info.kind {
                        // A menu closes the way a person closes one, with Esc.
                        protocol::WindowKind::Popup => {
                            input::key(1, true, 0, None, false);
                            input::key(1, false, 0, None, false);
                        }
                        protocol::WindowKind::Normal => ax::close(w.pid, window),
                    }
                }
            }
            Message::Focus(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    if w.info.kind == protocol::WindowKind::Normal {
                        *hub.focused.lock().unwrap() = Some(window);
                        ax::raise(w.pid, window);
                        // Reading every menu takes a moment; the connection
                        // carries on meanwhile.
                        // One reading per window at a time: a host that
                        // keeps asking gets the one that is under way.
                        if !reading().lock().unwrap().insert(window) {
                            return;
                        }
                        let send = session.sender();
                        let started =
                            thread::Builder::new().name("menus".into()).spawn(move || {
                                let menus = ax::menus(w.pid);
                                reading().lock().unwrap().remove(&window);
                                send(&Message::Menus(protocol::Menus { window, menus }));
                            });
                        if started.is_err() {
                            reading().lock().unwrap().remove(&window);
                        }
                    }
                }
            }
            Message::ActivateMenu(pick) => {
                if let Some(w) = hub.window(pick.window) {
                    raise_if_needed(hub, &w);
                    if let Err(e) = ax::activate_menu(w.pid, &pick.item) {
                        session.error(e);
                    }
                }
            }
            other => eprintln!("connection {}: ignoring {other:?}", session.id()),
        }
    }

    fn clipboard(&self) -> (u64, Option<String>) {
        let (count, text) = apps::clipboard();
        (count as u64, text)
    }

    fn set_clipboard(&self, text: &str) {
        apps::set_clipboard(text);
    }

    /// The person's Downloads folder, where browsers put what they fetch.
    fn downloads(&self) -> PathBuf {
        Path::new(&std::env::var_os("HOME").unwrap_or_else(|| "/tmp".into())).join("Downloads")
    }

    /// Opens a file as the Finder would: a disk image is mounted and its
    /// window shown, an installer package starts Installer.
    fn open_file(path: &Path) -> Result<(), String> {
        let status = Command::new("/usr/bin/open")
            .arg(path)
            .status()
            .map_err(|e| format!("opening {}: {e}", path.display()))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("macOS could not open {}", path.display()))
        }
    }
}

pub fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("permissions") => {
            let missing = input::request_permissions();
            if missing.is_empty() {
                println!("Screen Recording and Accessibility are allowed");
                return ExitCode::SUCCESS;
            }
            println!(
                "still to allow in System Settings › Privacy & Security: {}",
                missing.join(", ")
            );
            return ExitCode::FAILURE;
        }
        Some("apps") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&apps::installed()).unwrap()
            );
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let options = match Options::parse(
        &args,
        Path::new(&home).join("Library/Application Support/LosOS App Server/token"),
    ) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("macos-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let token = match options.token() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("macos-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let listener = match std::net::TcpListener::bind(options.listen) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("macos-app-server: listening on {}: {e}", options.listen);
            return ExitCode::FAILURE;
        }
    };
    // Asked now, while nobody is connected, so that macOS's own prompts
    // show the first time the server runs rather than mid-session.
    let missing = input::request_permissions();
    if !missing.is_empty() {
        eprintln!(
            "waiting for {} to be allowed in System Settings",
            missing.join(" and ")
        );
    }
    eprintln!("listening on {}", options.listen);

    let hub = Arc::new(Hub::new(token));
    let tracker = hub.clone();
    thread::Builder::new()
        .name("windows".into())
        .spawn(move || capture::track(&tracker))
        .expect("spawning the window thread");
    serve(&Arc::new(Mac), &hub, listener);

    // AppKit and ScreenCaptureKit hand some work to the main queue, which
    // only runs while the main thread runs its run loop.
    apps::run_main_loop();
    ExitCode::SUCCESS
}

/// Raises a window before input meant for it, when another was raised
/// since: on macOS's one screen windows overlap that the host shows side
/// by side, and a click goes to whatever is on top where it lands.
fn raise_if_needed(hub: &Hub, window: &Tracked) {
    if window.info.kind != protocol::WindowKind::Normal {
        return;
    }
    let mut focused = hub.focused.lock().unwrap();
    if *focused != Some(window.info.window) {
        *focused = Some(window.info.window);
        ax::raise(window.pid, window.info.window);
    }
}
