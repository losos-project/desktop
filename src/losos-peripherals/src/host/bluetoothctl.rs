//! `losos-peripherals bluetoothctl`: the control socket, what answers on
//! it, and the client that is the host's `bluetoothctl`.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;

use super::bluetooth::Bluetooth;
use super::{connect_when_up, Msg};
use crate::control::Caller;
use crate::guest::{Answer, Request, COMMAND};

/// The control socket: anyone signed in may use it, as BlueZ lets anyone
/// on the system bus use Bluetooth.
pub(super) fn control_socket(path: &Path) -> io::Result<UnixListener> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let _ = fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o666))?;
    Ok(listener)
}

/// Runs bluetoothctl in the Bluetooth machine, for one caller of the
/// control socket.
fn run_in_machine(cid: u32, args: &[String], wait: Duration) -> io::Result<Answer> {
    let mut conn = connect_when_up(cid, COMMAND, wait)?;
    let mut line = serde_json::to_vec(&Request {
        args: args.to_vec(),
    })
    .map_err(io::Error::other)?;
    line.push(b'\n');
    conn.write_all(&line)?;
    let mut answer = String::new();
    BufReader::new(conn).read_line(&mut answer)?;
    serde_json::from_str(&answer).map_err(io::Error::other)
}

/// Answers one `losos-peripherals bluetoothctl`: a Request line in, an
/// Answer line out. Turning the radio on turns Bluetooth on first, which
/// starts its machine and hands it the radio, and waits for BlueZ to see
/// it; turning it off turns Bluetooth off after. While Bluetooth is off
/// the machine is not running, so what Settings reads is answered here:
/// the radio, off, and no devices.
pub(super) fn bluetoothctl(
    caller: &Caller,
    cid: u32,
    shared: &Mutex<Bluetooth>,
    router: &Sender<Msg>,
) -> io::Result<()> {
    let request = caller.request()?;
    let words: Vec<&str> = request
        .args
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with("--") && a.parse::<u32>().is_err())
        .collect();
    let state = shared.lock().expect("not poisoned").clone();
    let answer = match words.as_slice() {
        ["power", "on"] => {
            if !state.on {
                router.send(Msg::SetBluetooth(true)).map_err(io::Error::other)?;
            }
            // Until BlueZ has the radio, `power on` would find none.
            let deadline = Instant::now() + Duration::from_mins(1);
            loop {
                let show = run_in_machine(cid, &["show".into()], Duration::from_mins(1));
                if show.as_ref().is_ok_and(|a| a.stdout.contains("Controller ")) || Instant::now() > deadline {
                    break;
                }
                thread::sleep(Duration::from_millis(500));
            }
            run_in_machine(cid, &request.args, Duration::from_secs(5))?
        }
        ["power", "off"] => {
            let answer = run_in_machine(cid, &request.args, Duration::from_secs(1)).unwrap_or_default();
            router.send(Msg::SetBluetooth(false)).map_err(io::Error::other)?;
            answer
        }
        _ if !state.on => match (words.first(), &state.radio) {
            (Some(&"show"), Some(name)) => Answer {
                status: 0,
                stdout: format!(
                    "Controller 00:00:00:00:00:00 (public)\n\tName: {name}\n\tAlias: {name}\n\tPowered: no\n"
                ),
                ..Default::default()
            },
            (Some(&"show"), None) => Answer {
                status: 1,
                stdout: "No default controller available\n".into(),
                ..Default::default()
            },
            (Some(&"devices"), _) => Answer::default(),
            _ => Answer {
                status: 1,
                stderr: "Bluetooth is off\n".into(),
                ..Default::default()
            },
        },
        _ => run_in_machine(cid, &request.args, Duration::from_mins(1))?,
    };
    let mut out = serde_json::to_vec(&answer).map_err(io::Error::other)?;
    out.push(b'\n');
    (&caller.conn).write_all(&out)
}

/// The client: what the host's `bluetoothctl` is, so Settings' Bluetooth
/// page reaches BlueZ in its machine unchanged.
///
/// # Errors
/// When the router cannot be reached or gives no whole answer.
pub fn bluetoothctl_client(control: &Path, args: Vec<String>) -> io::Result<i32> {
    let mut conn = UnixStream::connect(control)?;
    let mut line = serde_json::to_vec(&Request { args }).map_err(io::Error::other)?;
    line.push(b'\n');
    conn.write_all(&line)?;
    let mut answer = String::new();
    BufReader::new(conn).read_line(&mut answer)?;
    let answer: Answer = serde_json::from_str(&answer).map_err(io::Error::other)?;
    print!("{}", answer.stdout);
    eprint!("{}", answer.stderr);
    Ok(answer.status)
}
