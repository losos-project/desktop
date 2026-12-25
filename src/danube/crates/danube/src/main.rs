//! Danube, the LosOS web browser (docs/danube.md): WPE WebKit drawn inside
//! an mcsapi window, sandboxed with Hakoniwa.
//!
//!     danube [URL...]                 open a window, or tabs in the open one
//!     danube --captive-portal [URL]   the network sign-in window
//!     danube captive-watch            open that window when a portal appears
//!     danube --background URL --size WxH [--scale S]
//!                                     a page as derisk's desktop background,
//!                                     frames on stdout (background.rs)
//!
//! Started outside its sandbox, Danube builds it (danube-sandbox's
//! `browser` plan) and runs itself again inside; `--no-sandbox` skips that
//! for debugging. Inside, WebKit runs on this thread under GLib's main
//! loop (engine.rs) and the window on a second thread under winit's
//! (ui.rs), with the threads that feed WebKit commands (derisk's menus,
//! later `danube` runs, the captive portal's recheck) beside them in one
//! scope, so that all of them have ended when `run` returns.

mod args;
mod background;
mod captive;
mod config;
mod derisk;
mod downloads;
mod engine;
mod extensions;
mod ffi;
mod frame;
mod input;
mod instance;
mod library;
mod notify;
mod permissions;
mod portal;
mod sandbox;
mod shared;
mod start;
mod waker;
mod webauthn;
mod webkit;
mod window;

use std::convert::Infallible;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError};
use tracing_subscriber::EnvFilter;

use args::Args;
use instance::{hand_over, tell_instance};

/// Where losos-adblock compiles its lists (nixos/modules/adblock.nix).
const ADBLOCK_STATE: &str = "/var/lib/losos-adblock";

#[derive(Debug, thiserror::Error, miette::Diagnostic)]
enum Error {
    #[error("HOME is not set")]
    #[diagnostic(code(danube::home))]
    NoHome,
    #[error(transparent)]
    #[diagnostic(transparent)]
    Sandbox(#[from] danube_sandbox::Error),
    #[error("cannot open the window: {0}")]
    #[diagnostic(code(danube::window))]
    Window(String),
    #[error("{0}")]
    #[diagnostic(
        code(danube::background),
        help("danube --background https://example.org/ --size 1920x1080 [--scale 1.5]; file:/// works too")
    )]
    Background(String),
    #[error("{0}")]
    #[diagnostic(code(danube::background_page))]
    NotShown(String),
    #[error("{0}")]
    #[diagnostic(
        code(danube::extension),
        help("an extension is a .zip, .crx or .xpi, or an unpacked directory with manifest.json")
    )]
    Extension(String),
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal())
        .init();
    match run(args::args()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{:?}", miette::Report::new(error));
            ExitCode::FAILURE
        }
    }
}

/// A thread's signal to stop: nothing is ever sent on it, and it
/// disconnects when WebKit's thread drops the other end.
type Stop = Receiver<Infallible>;

/// Waits `for_` or until told to stop; `true` when told to stop.
fn stopped(stop: &Stop, for_: Duration) -> bool {
    matches!(stop.recv_timeout(for_), Err(RecvTimeoutError::Disconnected))
}

fn run(args: Args) -> Result<ExitCode, Error> {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("danube"));
    if args.watch {
        captive::watch(&exe);
    }
    let home = PathBuf::from(std::env::var_os("HOME").ok_or(Error::NoHome)?);
    let instance = home.join(".cache/danube/instance.sock");

    if let Some(what) = args.extension {
        return what.run(&home, &instance, &lang());
    }
    let background = args::background_page(&args)?;

    // One browser per profile: WebKit's storage is not shared between
    // processes, so a second `danube URL` hands its URLs to the first. A
    // background has a throwaway profile of its own.
    if !args.captive && background.is_none() && hand_over(&instance, &args.uris) {
        return Ok(ExitCode::SUCCESS);
    }

    if args.sandbox && std::env::var_os("DANUBE_SANDBOXED").is_none() {
        let shown = background.as_ref().and_then(|p| background::folder(&p.uri));
        return sandbox::sandboxed(&exe, &home, shown);
    }

    let settings = config::Settings::load(&home);
    // SAFETY: no other thread has started yet.
    unsafe {
        // JavaScriptCore reads its options from JSC_ variables in every
        // process, the web processes WebKit starts included.
        if !settings.jit {
            std::env::set_var("JSC_useJIT", "false");
        }
        // Set for a WebKit that honours it. Arch's wpewebkit does not, and
        // web processes stay in bwrap.
        if std::env::var_os("WEBKIT_SANDBOX_LAUNCHER").is_none() {
            if let Some(launcher) = exe
                .parent()
                .map(|d| d.join("danube-sandbox"))
                .filter(|p| p.exists())
            {
                std::env::set_var("WEBKIT_SANDBOX_LAUNCHER", launcher);
            }
        }
    }

    match background {
        Some(page) => start::show_page(page, &home, settings),
        None => start::open_window(&args, &home, &instance, settings),
    }
}

/// The person's language for extensions' messages, from the locale
/// (`sk_SK.UTF-8` is `sk_SK`); English when unset.
fn lang() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .map(|v| v.split(['.', '@']).next().unwrap_or("").to_owned())
        .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
        .unwrap_or_else(|| "en".to_owned())
}
