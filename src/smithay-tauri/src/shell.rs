//! The Tauri shell process that talks to the compositor over IPC.

use crate::ipc::Command;
use crate::ipc_client::IpcClient;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::Emitter;

const IPC_ENV: &str = "SMITHAY_TAURI_IPC";
const EVENT_NAME: &str = "smithay-tauri://event";

/// Runs the Tauri shell application.
pub fn run() -> miette::Result<()> {
    tauri::Builder::default()
        .plugin(plugin())
        .run(tauri::generate_context!())
        .map_err(|error| miette::miette!("running the Tauri shell: {error}"))
}

fn plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("smithay-tauri")
        .invoke_handler(tauri::generate_handler![
            windows, outputs, focus, close, spawn, screenshot
        ])
        .setup(|app, _api| {
            let app_handle = app.clone();
            std::thread::spawn(move || {
                loop {
                    match std::env::var(IPC_ENV) {
                        Ok(path) => match IpcClient::subscribe(Path::new(&path)) {
                            Ok(events) => {
                                for event in events {
                                    match event {
                                        Ok(value) => {
                                            if let Err(error) = app_handle.emit(EVENT_NAME, value) {
                                                tracing::warn!(
                                                    %error,
                                                    "failed to emit shell event"
                                                );
                                            }
                                        }
                                        Err(error) => {
                                            tracing::warn!(
                                                %error,
                                                "shell event stream failed"
                                            );
                                            break;
                                        }
                                    }
                                }
                            }
                            Err(error) => {
                                tracing::warn!(
                                    %error,
                                    "failed to subscribe to compositor IPC"
                                );
                            }
                        },
                        Err(error) => {
                            tracing::warn!(%error, "{IPC_ENV} is not available");
                        }
                    }

                    std::thread::sleep(Duration::from_millis(500));
                }
            });
            Ok(())
        })
        .build()
}

#[tauri::command]
fn windows() -> Result<Value, String> {
    call(Command::Windows)
}

#[tauri::command]
fn outputs() -> Result<Value, String> {
    call(Command::Outputs)
}

#[tauri::command]
fn focus(window: u64) -> Result<Value, String> {
    call(Command::Focus { window })
}

#[tauri::command]
fn close(window: u64) -> Result<Value, String> {
    call(Command::Close { window })
}

#[tauri::command]
fn spawn(command: Vec<String>) -> Result<Value, String> {
    call(Command::Spawn { command })
}

#[tauri::command]
fn screenshot(path: PathBuf) -> Result<Value, String> {
    call(Command::Screenshot { path })
}

fn call(command: Command) -> Result<Value, String> {
    let path = std::env::var(IPC_ENV).map_err(|error| format!("{IPC_ENV}: {error}"))?;
    let mut client = IpcClient::connect(Path::new(&path)).map_err(|error| error.to_string())?;
    client.call(command).map_err(|error| error.to_string())
}
