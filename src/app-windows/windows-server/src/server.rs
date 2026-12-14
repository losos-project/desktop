//! Windows' side of the app server: what differs from any guest's. The
//! connections, the token and the messages every guest answers the same way
//! are `app-server-core`'s; this is how Windows lists and starts apps,
//! tracks and captures windows, and takes input.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use app_server_core::{serve, Guest, Hub, Options, Session, Tracked};
use app_windows_protocol::{self as protocol, AppInfo, Message, Welcome, WindowRef};
use windows::core::PCWSTR;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::{apps, encode, input, menus, windows as tracker};

struct Windows {
    hub: Arc<Hub>,
}

/// What one connection keeps between its messages.
struct Held {
    pointer: input::PointerState,
    keyboard: input::Keyboard,
}

impl Guest for Windows {
    type Connection = Held;

    fn describe(&self) -> &'static str {
        "this Windows' app server"
    }

    fn welcome(&self) -> Welcome {
        Welcome {
            version: protocol::VERSION,
            name: apps::computer_name(),
            system: apps::system_version(),
            // Windows asks nobody to allow capture or input.
            missing: Vec::new(),
            encoder: encode::Encoder::kind().to_owned(),
        }
    }

    fn apps(&self) -> Vec<AppInfo> {
        apps::installed()
    }

    fn launch(&self, id: &str) -> Result<(), String> {
        // A running app comes forward rather than starting a second copy.
        let running = self
            .hub
            .windows
            .lock()
            .unwrap()
            .values()
            .find(|w| w.info.app == id && w.info.kind == protocol::WindowKind::Normal)
            .map(|w| w.info.window);
        if let Some(window) = running {
            input::raise(window);
            return Ok(());
        }
        apps::launch(id)
    }

    fn connect(&self) -> Held {
        Held {
            pointer: input::PointerState::default(),
            keyboard: input::Keyboard::default(),
        }
    }

    fn disconnect(&self, held: &mut Held) {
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
                    input::resize(&w, r.width, r.height);
                }
            }
            Message::Close(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    match w.info.kind {
                        // A menu closes the way a person closes one, with Esc.
                        protocol::WindowKind::Popup => input::escape(),
                        protocol::WindowKind::Normal => input::close(window),
                    }
                }
            }
            Message::Focus(WindowRef { window }) => {
                if let Some(w) = hub.window(window) {
                    if w.info.kind == protocol::WindowKind::Normal {
                        *hub.focused.lock().unwrap() = Some(window);
                        input::raise(window);
                        session.reply(&Message::Menus(protocol::Menus {
                            window,
                            menus: menus::read(window),
                        }));
                    }
                }
            }
            Message::ActivateMenu(pick) => {
                if hub.window(pick.window).is_some() {
                    if let Err(e) = menus::activate(pick.window, &pick.item) {
                        session.error(e);
                    }
                }
            }
            other => eprintln!("connection {}: ignoring {other:?}", session.id()),
        }
    }

    fn clipboard(&self) -> (u64, Option<String>) {
        apps::clipboard()
    }

    fn set_clipboard(&self, text: &str) {
        apps::set_clipboard(text);
    }

    /// The person's Downloads folder, where browsers put what they fetch.
    fn downloads(&self) -> PathBuf {
        Path::new(&std::env::var_os("USERPROFILE").unwrap_or_else(|| "C:\\Users\\Public".into()))
            .join("Downloads")
    }

    /// Opens a file as a double click in File Explorer would: an installer
    /// starts, a document opens in its program.
    fn open_file(path: &Path) -> Result<(), String> {
        let file: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let open: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(open.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if result.0 as usize > 32 {
            Ok(())
        } else {
            Err(format!("Windows could not open {}", path.display()))
        }
    }
}

/// Raises a window before input meant for it, when another was raised
/// since: a click goes to whatever is on top where it lands.
fn raise_if_needed(hub: &Hub, window: &Tracked) {
    if window.info.kind != protocol::WindowKind::Normal {
        return;
    }
    let mut focused = hub.focused.lock().unwrap();
    if *focused != Some(window.info.window) {
        *focused = Some(window.info.window);
        input::raise(window.info.window);
    }
}

/// What the process needs before it touches a window: COM, Media
/// Foundation, and real pixels instead of Windows' stretched ones.
pub fn prepare() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if let Err(e) = encode::startup() {
        eprintln!("starting Media Foundation: {e}");
    }
}

/// Starts the server on `listener`: the window thread, the connections.
pub fn start(token: String, listener: TcpListener) -> Arc<Hub> {
    let hub = Arc::new(Hub::new(token));
    let tracking = hub.clone();
    thread::Builder::new()
        .name("windows".into())
        .spawn(move || tracker::track(&tracking))
        .expect("spawning the window thread");
    serve(&Arc::new(Windows { hub: hub.clone() }), &hub, listener);
    hub
}

pub fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    prepare();
    match args.first().map(String::as_str) {
        Some("apps") => {
            println!(
                "{}",
                serde_json::to_string_pretty(&apps::installed()).unwrap()
            );
            return ExitCode::SUCCESS;
        }
        Some("selftest") => return crate::selftest::run(&args[1..]),
        _ => {}
    }
    let data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    let options = match Options::parse(
        &args,
        Path::new(&data).join("LosOS App Server").join("token"),
    ) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("windows-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let token = match options.token() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("windows-app-server: {e}");
            return ExitCode::from(2);
        }
    };
    let listener = match TcpListener::bind(options.listen) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("windows-app-server: listening on {}: {e}", options.listen);
            return ExitCode::FAILURE;
        }
    };
    eprintln!("listening on {}", options.listen);
    start(token, listener);
    // The threads do the work; this one only has to stay.
    loop {
        thread::park();
    }
}
