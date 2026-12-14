//! `windows-app-server selftest [OUTDIR]`: the server and a client of its own
//! on this machine, which lists the apps, starts Notepad, watches its window
//! for a few seconds, types into it and keeps every window's H.264 as
//! `window-ID.h264` for someone to decode and look at. CI runs it on
//! GitHub's Windows runners (.github/workflows/app-windows.yml).
//!
//! It stands in for the host: a Windows runner has no LosOS desktop to
//! connect from.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use app_windows_protocol::{self as protocol, Hello, Message, Text, WindowKind, WindowRef};

use crate::encode::nal_types;

pub fn run(args: &[String]) -> ExitCode {
    let out: PathBuf = args.first().map_or("selftest-out".into(), PathBuf::from);
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("{}: {e}", out.display());
        return ExitCode::FAILURE;
    }
    match test(&out) {
        Ok(()) => {
            println!("selftest passed");
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("selftest failed: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Seen {
    pictures: u32,
    keyframes: u32,
    sps: bool,
    idr: bool,
    size: (u32, u32),
    file: File,
}

fn test(out: &std::path::Path) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    crate::server::start("selftest".into(), listener);

    let stream = TcpStream::connect(address).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .map_err(|e| e.to_string())?;
    let mut write = stream.try_clone().map_err(|e| e.to_string())?;
    let mut read = BufReader::new(stream);
    let send = |w: &mut TcpStream, m: Message| protocol::write(w, &m).map_err(|e| e.to_string());

    send(
        &mut write,
        Message::Hello(Hello {
            version: protocol::VERSION,
            token: "selftest".into(),
        }),
    )?;
    let welcome = loop {
        match next(&mut read)? {
            Some(Message::Welcome(w)) => break w,
            Some(Message::Error(e)) => return Err(e.message),
            _ => {}
        }
    };
    println!(
        "welcome: {} running {}, {} encoder",
        welcome.name, welcome.system, welcome.encoder
    );

    send(&mut write, Message::ListApps)?;
    let apps = loop {
        if let Some(Message::Apps(a)) = next(&mut read)? {
            break a;
        }
    };
    let with_icon = apps.iter().filter(|a| a.icon.is_some()).count();
    println!("{} apps, {with_icon} with an icon", apps.len());
    for app in apps.iter().take(8) {
        println!("  {} ({})", app.name, app.id);
    }
    std::fs::write(
        out.join("apps.json"),
        serde_json::to_string_pretty(
            &apps
                .iter()
                .map(|a| serde_json::json!({"id": a.id, "name": a.name, "icon": a.icon.is_some()}))
                .collect::<Vec<_>>(),
        )
        .unwrap(),
    )
    .map_err(|e| e.to_string())?;
    if apps.is_empty() {
        return Err("Windows listed no apps".into());
    }

    // An app with a window of its own and a text box to type into.
    let mut notepad = Command::new("notepad.exe")
        .spawn()
        .map_err(|e| format!("starting notepad.exe: {e}"))?;
    send(&mut write, Message::Watch)?;

    let deadline = Instant::now() + Duration::from_secs(90);
    let mut windows = BTreeMap::new();
    let mut seen: BTreeMap<u32, Seen> = BTreeMap::new();
    let mut typed: Option<Instant> = None;
    let mut first_picture: Option<Instant> = None;
    let mut finish: Option<Instant> = None;
    while Instant::now() < deadline && finish.is_none_or(|f| Instant::now() < f) {
        match next(&mut read)? {
            Some(Message::WindowOpened(w)) | Some(Message::WindowChanged(w)) => {
                if windows.insert(w.window, w.clone()).is_none() {
                    println!(
                        "window {} opened: {:?} \"{}\" {}x{} at {},{} scale {}",
                        w.window, w.kind, w.title, w.width, w.height, w.x, w.y, w.scale
                    );
                }
            }
            Some(Message::WindowClosed(WindowRef { window })) => {
                windows.remove(&window);
            }
            Some(Message::Video(v)) => {
                first_picture.get_or_insert_with(Instant::now);
                let entry = seen.entry(v.window).or_insert_with(|| Seen {
                    pictures: 0,
                    keyframes: 0,
                    sps: false,
                    idr: false,
                    size: (0, 0),
                    file: File::create(out.join(format!("window-{}.h264", v.window))).unwrap(),
                });
                let types = nal_types(&v.data);
                entry.pictures += 1;
                entry.keyframes += u32::from(v.keyframe);
                entry.sps |= types.contains(&7);
                entry.idr |= types.contains(&5);
                entry.size = (v.width, v.height);
                entry.file.write_all(&v.data).map_err(|e| e.to_string())?;
            }
            Some(Message::Error(e)) => println!("server error: {}", e.message),
            _ => {}
        }
        // Once Notepad's window has pictures: focus it, type, watch the
        // typing arrive, then finish.
        let notepad_window = windows
            .values()
            .find(|w| w.kind == WindowKind::Normal && seen.contains_key(&w.window));
        if let (Some(w), None) = (notepad_window, typed) {
            if first_picture.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) {
                send(&mut write, Message::Focus(WindowRef { window: w.window }))?;
                send(
                    &mut write,
                    Message::Text(Text {
                        window: w.window,
                        text: "Hello from LosOS".into(),
                    }),
                )?;
                typed = Some(Instant::now());
                finish = Some(Instant::now() + Duration::from_secs(5));
            }
        }
    }
    let _ = notepad.kill();

    for (id, s) in &seen {
        println!(
            "window {id}: {} pictures, {} keyframes, {}x{}, sps {}, idr {}",
            s.pictures, s.keyframes, s.size.0, s.size.1, s.sps, s.idr
        );
    }
    if typed.is_none() {
        return Err("no window sent any pictures".into());
    }
    let good = seen
        .values()
        .any(|s| s.keyframes >= 1 && s.sps && s.idr && s.pictures >= 5);
    if good {
        Ok(())
    } else {
        Err("no window sent a decodable stream".into())
    }
}

fn next(read: &mut BufReader<TcpStream>) -> Result<Option<Message>, String> {
    match protocol::read(read) {
        Ok(m) => Ok(Some(m)),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(format!("reading from the server: {e}")),
    }
}
