//! A Smithay Wayland compositor whose desktop shell is a Tauri webview.
//!
//! The `smithay-tauri` binary either runs the compositor or, when invoked as
//! `smithay-tauri shell`, runs the Tauri shell process that talks to it over
//! the JSON-lines Unix socket IPC.

pub mod compositor;
pub mod ipc;
pub mod ipc_client;
pub mod layout;
pub mod shell;
