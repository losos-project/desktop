//! What the `losos` command does for this program: opening a box in a
//! terminal, and searching the boxes it is signed in to.

use std::io::{self, BufRead};
use std::process::{Command, ExitCode};

use miette::{bail, IntoDiagnostic, Result, WrapErr};
use serde_json::{json, Value};
use tracing::{debug, warn};

/// Opens `url` in `losos`, signing in first when `losos hosts` does not list
/// it. Runs in a terminal window of its own, which closes when this returns,
/// so a failure waits for Enter: `losos` has said what went wrong, and the
/// window should stay until it has been read.
pub(super) fn terminal(url: &str) -> ExitCode {
    let result = (|| -> Result<()> {
        let hosts = Command::new("losos")
            .arg("hosts")
            .output()
            .into_diagnostic()
            .wrap_err("cannot run losos")?;
        let listed = String::from_utf8_lossy(&hosts.stdout);
        if !losos_boxes::logged_in_hosts(&listed).any(|h| h == url) {
            run_losos(&["login", url])?;
        }
        run_losos(&["open", url])
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(report) => {
            warn!(%url, "{report}");
            eprint!("\nPress Enter to close this window.");
            let _ = io::stdin().lock().read_line(&mut String::new());
            ExitCode::FAILURE
        }
    }
}

fn run_losos(args: &[&str]) -> Result<()> {
    let status = Command::new("losos")
        .args(args)
        .status()
        .into_diagnostic()
        .wrap_err("cannot run losos")?;
    if !status.success() {
        bail!("losos {} did not finish", args[0]);
    }
    Ok(())
}

/// The most boxes one search asks: each is two calls through `losos`.
const SEARCH_BOXES: usize = 3;

/// Prints, as one JSON object `{"hits": [...]}`, what the boxes `losos` is
/// signed in to find for `text` in LosOS Cloud's files and LosOS Repos'
/// repositories (`losos_boxes::text_hits` has a row's shape). It is how
/// derisk's command palette searches the boxes (docs/losos-boxes.md, "In
/// the command palette"), and it asks nothing of the person: with the
/// keyring locked it finds nothing rather than have the keyring ask for its
/// password, and a box that does not answer is left out.
pub(super) fn search(text: &str) -> Result<()> {
    let hits = if keyring_unlocked() {
        let hosts = Command::new("losos")
            .args(["--lang", "en", "hosts"])
            .output()
            .into_diagnostic()
            .wrap_err("cannot run losos")?;
        let listed = String::from_utf8_lossy(&hosts.stdout);
        let boxes: Vec<&str> = losos_boxes::logged_in_boxes(&listed)
            .take(SEARCH_BOXES)
            .collect();
        let paths = losos_boxes::text_paths(text);
        // Every call at once: each is a round trip to a box and a search
        // there, and the palette is waiting.
        std::thread::scope(|scope| {
            let calls: Vec<_> = boxes
                .iter()
                .flat_map(|url| paths.iter().map(move |(app, path)| (*url, *app, path)))
                .map(|(url, app, path)| {
                    scope.spawn(move || {
                        let answer = call(url, path).unwrap_or_else(|report| {
                            debug!(%url, %path, "{report}");
                            Value::Null
                        });
                        losos_boxes::text_hits(url, app, &answer)
                    })
                })
                .collect();
            calls
                .into_iter()
                .flat_map(|call| call.join().unwrap_or_default())
                .collect::<Vec<_>>()
        })
    } else {
        debug!("the keyring is locked: no box is searched");
        Vec::new()
    };
    println!("{}", json!({ "hits": hits }));
    Ok(())
}

/// `losos call GET <path>` on the box at `url`: its answer's body, which
/// `losos` prints on stdout, the status going to stderr.
fn call(url: &str, path: &str) -> Result<Value> {
    let output = Command::new("losos")
        .args(["--host", url, "call", "GET", path])
        .output()
        .into_diagnostic()
        .wrap_err("cannot run losos")?;
    if !output.status.success() {
        bail!(
            "losos call failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    serde_json::from_slice(&output.stdout)
        .into_diagnostic()
        .wrap_err("losos call printed no JSON")
}

/// Whether the Secret Service's default collection, where `losos` keeps its
/// tokens, is open. `losos` asks it to unlock, which makes GNOME Keyring
/// show a password window; a search typed into the palette must not. With
/// no keyring, or no collection yet, nothing has been signed in to either.
pub(super) fn keyring_unlocked() -> bool {
    Command::new("busctl")
        .args([
            "--user",
            "get-property",
            "org.freedesktop.secrets",
            "/org/freedesktop/secrets/aliases/default",
            "org.freedesktop.Secret.Collection",
            "Locked",
        ])
        .output()
        .is_ok_and(|out| out.status.success() && out.stdout.trim_ascii() == b"b false")
}
