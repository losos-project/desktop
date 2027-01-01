//! One connection to derisk's agent socket: registers the menus and the
//! palette data, and passes on what is picked.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, TryRecvError};
use serde_json::{json, Value};
use tracing::warn;

use super::commands::{command, ADDRESS};
use super::library::{library_command, with_library};
use super::menus::menus;
use super::palette::{palette_command, palette_data, show_palette};
use super::{Update, APP_ID};
use danube_shared::Commands;

enum Asked {
    State,
    Register,
    /// The palette data registered; a refusal is an older derisk without
    /// the browser plugin, which keeps its menus.
    RegisterPalette,
    /// The palette shown; its answer says nothing Danube acts on.
    Palette,
}

/// The window is gone.
pub(super) struct Stopped;

/// Takes what the window sent since the last look; `Err` once it is gone.
fn take(updates: &Receiver<Update>, current: &mut Update) -> Result<(), Stopped> {
    loop {
        match updates.try_recv() {
            Ok(update) => *current = update,
            Err(TryRecvError::Empty) => return Ok(()),
            Err(TryRecvError::Disconnected) => return Err(Stopped),
        }
    }
}

/// One connection, until derisk closes it (`Ok`) or the window is gone.
pub(super) fn session(
    commands: &Commands,
    updates: &Receiver<Update>,
    current: &mut Update,
    mut stream: UnixStream,
) -> Result<(), Stopped> {
    let Ok(reader) = stream.try_clone() else {
        return Ok(());
    };
    let (lines_tx, lines) = crossbeam_channel::bounded(16);
    // The reader blocks on the socket; the loop below closes the socket
    // to end it, so the scope always finishes.
    thread::scope(|s| {
        s.spawn(move || {
            for line in BufReader::new(reader).lines() {
                let Ok(line) = line else { break };
                if lines_tx.send(line).is_err() {
                    break;
                }
            }
        });
        let result = talk(commands, updates, current, &mut stream, &lines);
        let _ = stream.shutdown(Shutdown::Both);
        result
    })
}

fn talk(
    commands: &Commands,
    updates: &Receiver<Update>,
    current: &mut Update,
    stream: &mut UnixStream,
    lines: &Receiver<String>,
) -> Result<(), Stopped> {
    let mut asked: VecDeque<Asked> = VecDeque::new();
    let mut registered: Option<(u64, Value)> = None;
    // The palette data derisk holds; sent again only when it changes.
    let mut registered_palette: Option<Value> = None;
    // Palette requests already passed on; the window only counts up.
    let mut palette = current.palette;
    let send =
        |stream: &mut UnixStream, request: Value, what: Asked, asked: &mut VecDeque<Asked>| {
            let mut line = request.to_string().into_bytes();
            line.push(b'\n');
            asked.push_back(what);
            stream.write_all(&line).is_ok()
        };
    loop {
        take(updates, current)?;
        if current.palette > palette {
            palette = current.palette;
            if !send(stream, show_palette(), Asked::Palette, &mut asked) {
                return Ok(());
            }
        }
        let data = palette_data(&current.tabs, current.active, &current.extensions);
        if registered_palette.as_ref() != Some(&data) {
            let request = json!({"method": "register_palette", "source": "danube", "data": data});
            if !send(stream, request, Asked::RegisterPalette, &mut asked) {
                return Ok(());
            }
            registered_palette = Some(data);
        }
        if asked.is_empty() && !send(stream, json!({"method": "state"}), Asked::State, &mut asked) {
            return Ok(());
        }
        let line = match lines.recv_timeout(Duration::from_secs(1)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["event"] == "menu" {
            let item = message["item"].as_str().unwrap_or_default();
            if item == ADDRESS {
                if !send(stream, show_palette(), Asked::Palette, &mut asked) {
                    return Ok(());
                }
            } else if let Some(command) = library_command(item, current.active)
                .or_else(|| command(item, &current.tabs, current.active, &current.extensions))
            {
                commands.send(command);
            }
            continue;
        }
        if message["event"] == "palette" && message["source"] == "danube" {
            if let Some(command) = palette_command(&message["command"]) {
                commands.send(command);
            } else {
                warn!(command = %message["command"], "a palette command Danube cannot do");
            }
            continue;
        }
        match asked.pop_front() {
            Some(Asked::State) if message["ok"] == true => {
                let menus = with_library(
                    menus(
                        &current.tabs,
                        current.active,
                        current.filters,
                        &current.extensions,
                    ),
                    &current.tabs,
                    current.active,
                    &current.history,
                    &current.bookmarks,
                );
                let window = message["result"]["windows"].as_array().and_then(|windows| {
                    windows
                        .iter()
                        .find(|w| w["app_id"] == APP_ID && w["title"] == current.title.as_str())
                });
                let Some(window) = window.and_then(|w| w["id"].as_u64()) else {
                    continue;
                };
                if registered.as_ref() == Some(&(window, menus.clone())) {
                    // Nothing changed; ask again in a second, or sooner
                    // when the window has news.
                    match updates.recv_timeout(Duration::from_secs(1)) {
                        Ok(update) => *current = update,
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => return Err(Stopped),
                    }
                    continue;
                }
                let request = json!({"method": "register_menu", "window": window, "menus": menus});
                if !send(stream, request, Asked::Register, &mut asked) {
                    return Ok(());
                }
                registered = Some((window, menus));
            }
            Some(Asked::Register) if message["ok"] != true => {
                warn!(error = %message["error"], "derisk refused the menus");
                registered = None;
            }
            Some(Asked::RegisterPalette) if message["ok"] != true => {
                // Not sent again until the tabs change: the menus still
                // list them, so an older derisk loses nothing but rows.
                warn!(error = %message["error"], "derisk refused the palette data");
            }
            _ => {}
        }
    }
}
