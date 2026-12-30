//! The caller's end, on the host.

use std::io::{self, IsTerminal, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};

use losos_vm_call::{
    encode_args, read_frame, write_frame, ARGS, EXIT, SOCKET_DIR, STDERR, STDIN, STDIN_END, STDOUT,
};

/// Makes the call `name` through the host's relay and passes the command's
/// output on as it comes. Returns the command's exit status.
pub(super) fn call(name: &str, args: &[String]) -> Result<i32> {
    let path = Path::new(SOCKET_DIR).join(format!("{name}.sock"));
    let socket = UnixStream::connect(&path)
        .into_diagnostic()
        .wrap_err_with(|| format!("cannot reach {} (is the machine running?)", path.display()))?;
    let mut to_relay = socket.try_clone().into_diagnostic()?;
    write_frame(&mut to_relay, ARGS, &encode_args(args)).into_diagnostic()?;

    // A terminal is a person, not input: the commands called this way read
    // input from a pipe (nmcli's passwd-file /dev/stdin), and forwarding a
    // terminal would take keystrokes the shell is owed after the command
    // ends. So a terminal's input ends at once.
    let stdin = io::stdin();
    let forward_stdin = !stdin.is_terminal();
    std::thread::spawn(move || {
        if forward_stdin {
            let mut stdin = stdin.lock();
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                match stdin.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if write_frame(&mut to_relay, STDIN, &buf[..n]).is_err() {
                            return;
                        }
                    }
                }
            }
        }
        let _ = write_frame(&mut to_relay, STDIN_END, &[]);
    });

    let mut from_relay = socket;
    let (mut stdout, mut stderr) = (io::stdout().lock(), io::stderr().lock());
    loop {
        let Some((tag, payload)) = read_frame(&mut from_relay).into_diagnostic()? else {
            bail!("the machine hung up before {name} finished");
        };
        match tag {
            STDOUT => {
                // A reader that went away (`nmcli ... | head`) ends the call,
                // as it would end the command here.
                if stdout
                    .write_all(&payload)
                    .and_then(|()| stdout.flush())
                    .is_err()
                {
                    return Ok(141);
                }
            }
            STDERR => {
                let _ = stderr.write_all(&payload);
                let _ = stderr.flush();
            }
            EXIT => {
                let code = <[u8; 4]>::try_from(payload.as_slice())
                    .map(i32::from_be_bytes)
                    .map_err(|_| miette!("a malformed exit status"))?;
                return Ok(code);
            }
            other => {
                bail!("an unknown frame {other:#x} from the machine");
            }
        }
    }
}
