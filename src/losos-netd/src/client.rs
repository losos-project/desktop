//! The commands that ask the running daemon: a request on its control
//! socket, and the answer printed as nmcli would.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::ExitCode;

use losos_netd::{nmcli, CONTROL};

use crate::daemon;

/// Sends a command line to the daemon and prints its answer, as nmcli
/// would: the output on stdout and status 0, or the error on stderr and
/// nmcli's status for it.
pub fn client(args: &[String]) -> ExitCode {
    match ask(args) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(e) => {
            // nmcli's status when NetworkManager is not running.
            eprintln!("Error: NetworkManager is not running. ({e})");
            ExitCode::from(8)
        }
    }
}

fn ask(args: &[String]) -> io::Result<i32> {
    // A passwd-file holds the secret, which is read here, where the caller
    // can read it (it is the call's stdin as often as not), and sent after
    // the arguments.
    let secret = match nmcli::parse(args) {
        Ok(nmcli::Command {
            request:
                nmcli::Request::Up {
                    passwd_file: Some(file),
                    ..
                },
            ..
        }) => {
            let mut text = Vec::new();
            if file == "/dev/stdin" || file == "-" {
                io::stdin().read_to_end(&mut text)?;
            } else {
                std::fs::File::open(&file)?.read_to_end(&mut text)?;
            }
            text
        }
        _ => Vec::new(),
    };
    let mut request = Vec::new();
    for arg in args {
        request.extend_from_slice(arg.as_bytes());
        request.push(0);
    }
    request.push(0);
    request.extend_from_slice(&secret);

    let mut stream = UnixStream::connect(CONTROL)?;
    stream.write_all(&request)?;
    stream.shutdown(std::net::Shutdown::Write)?;

    let monitor = matches!(
        nmcli::parse(args),
        Ok(nmcli::Command {
            request: nmcli::Request::Monitor,
            ..
        })
    );
    if monitor {
        let mut code = None;
        let mut stdout = io::stdout();
        daemon::read_lines(stream, |line| {
            if code.is_none() {
                code = line.parse::<i32>().ok();
                return code == Some(0);
            }
            writeln!(stdout, "{line}")
                .and_then(|()| stdout.flush())
                .is_ok()
        });
        return Ok(code.unwrap_or(1));
    }

    let mut answer = Vec::new();
    stream.read_to_end(&mut answer)?;
    let answer = String::from_utf8_lossy(&answer);
    let (code, text) = answer.split_once('\n').unwrap_or((&answer, ""));
    let code: i32 = code
        .trim()
        .parse()
        .map_err(|_| io::Error::other("a garbled answer"))?;
    if code == 0 {
        print!("{text}");
    } else {
        eprintln!("Error: {}", text.trim_end());
    }
    Ok(code)
}
