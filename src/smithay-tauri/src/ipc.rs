//! JSON-lines IPC protocol between the compositor and the shell.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A request envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    #[serde(flatten)]
    pub command: Command,
}

/// A request method and its parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Command {
    Windows,
    Outputs,
    Focus {
        window: u64,
    },
    Close {
        window: u64,
    },
    Spawn {
        command: Vec<String>,
    },
    Screenshot {
        path: PathBuf,
    },
    /// Whether the shell is mapped, and how many windows are managed.
    Status,
    Subscribe,
    Quit,
}

/// A managed window as reported by the compositor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: u64,
    pub app_id: Option<String>,
    pub title: Option<String>,
    pub focused: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// An output as reported by the compositor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub refresh_mhz: i32,
}

/// A reply to a request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Reply {
    Ok { id: u64, ok: serde_json::Value },
    Error { id: u64, error: String },
}

/// An event sent after a subscription.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    WindowOpened { window: WindowInfo },
    WindowChanged { window: WindowInfo },
    WindowClosed { id: u64 },
    FocusChanged { id: Option<u64> },
    ShellMapped {},
}

/// Decodes one request line.
pub fn decode_request(line: &str) -> Result<Request, serde_json::Error> {
    serde_json::from_str(line)
}

/// Encodes a value as one JSON line.
pub fn encode_line<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    Ok(line)
}

/// Returns the IPC socket path for a Wayland socket name.
pub fn socket_path(runtime_dir: &Path, wayland_socket: &str) -> PathBuf {
    runtime_dir.join(format!("smithay-tauri-{wayland_socket}.sock"))
}
