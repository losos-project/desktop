//! Both kinds of run, over a socket pair, with a shell for the machine.

use std::os::unix::net::UnixStream;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use losos_vm_call::encode_args;

use crate::{Host, Job, Launch, Runner, Size, Tag, Token};

/// Runs a job's one argument as a shell script, here. Stopping it makes the
/// file that the script waits for.
struct Shell {
    stopped: Arc<AtomicBool>,
}

impl Launch for Shell {
    fn command(&self, job: &Job) -> Command {
        let mut command = Command::new("sh");
        command.arg("-c").args(&job.args);
        command
    }

    fn stop(&self, job: &Job) {
        self.stopped.store(true, Ordering::Release);
        for file in &job.args[1..] {
            std::fs::write(file, "").unwrap();
        }
    }
}

/// The host's end, past the greeting, with the machine's end running, which
/// says whether it had to stop the command.
fn machine() -> (UnixStream, JoinHandle<bool>) {
    let (mut host, guest) = UnixStream::pair().unwrap();
    let token = Token::new().unwrap();
    let known = token.text().as_bytes().to_vec();
    let thread = std::thread::spawn(move || {
        let runner = Runner::new(guest, &token).unwrap();
        let stopped = Arc::new(AtomicBool::new(false));
        let shell = Shell {
            stopped: Arc::clone(&stopped),
        };
        runner.run(token, &shell).unwrap();
        stopped.load(Ordering::Acquire)
    });
    assert_eq!(Tag::receive(&mut host).unwrap(), Some((Tag::Hello, known)));
    (host, thread)
}

/// Everything of one kind until the command exits, and its status.
fn follow(host: &mut UnixStream, kind: Tag) -> (String, i32) {
    let mut text = Vec::new();
    loop {
        match Tag::receive(host).unwrap().unwrap() {
            (Tag::Exit, status) => {
                let status = i32::from_be_bytes(status.try_into().unwrap());
                return (String::from_utf8(text).unwrap(), status);
            }
            (tag, payload) if tag == kind => text.extend(payload),
            _ => {}
        }
    }
}

#[test]
fn pipes_carry_input_output_errors_and_status() {
    let (mut host, thread) = machine();
    let script = "cat; echo wrong >&2; test -t 1 || exit 7";
    Tag::Args.send(&mut host, &encode_args(&[script])).unwrap();
    Tag::Input.send(&mut host, b"typed").unwrap();
    Tag::InputEnd.send(&mut host, &[]).unwrap();
    assert_eq!(follow(&mut host, Tag::Output), ("typed".to_owned(), 7));
    drop(host);
    assert!(!thread.join().unwrap());
}

#[test]
fn a_terminal_has_the_hosts_size_and_follows_it() {
    let (mut host, thread) = machine();
    let send_size = |host: &mut UnixStream, rows, columns| {
        let size = Size { rows, columns };
        Tag::Size.send(host, &size.encode()).unwrap();
    };
    Tag::Terminal.send(&mut host, b"xterm").unwrap();
    send_size(&mut host, 30, 90);
    let script = "test -t 0 && test -t 1 && test -t 2 && stty size; read -r line; stty size";
    Tag::Args.send(&mut host, &encode_args(&[script])).unwrap();
    send_size(&mut host, 40, 120);
    Tag::Input.send(&mut host, b"\r").unwrap();
    let (text, status) = follow(&mut host, Tag::Output);
    assert!(text.ends_with("40 120\r\n"), "{text:?}");
    assert_eq!(status, 0);
    drop(host);
    assert!(!thread.join().unwrap());
}

#[test]
fn a_host_that_goes_stops_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("stop");
    let (mut host, thread) = machine();
    // It reads none of its input, which fills the pipe to it.
    let script = "while ! test -e \"$0\"; do sleep 0.05; done";
    let args = [script, file.to_str().unwrap()];
    Tag::Args.send(&mut host, &encode_args(&args)).unwrap();
    for _ in 0..3 {
        Tag::Input.send(&mut host, &vec![0; 64 * 1024]).unwrap();
    }
    drop(host);
    assert!(thread.join().unwrap());
}

#[test]
fn only_what_reads_input_is_given_it() {
    let reads = |line: &str| {
        let args: Vec<String> = line.split(' ').map(str::to_owned).collect();
        Host::<UnixStream>::reads(&args)
    };
    assert!(reads("run org.gnu.sed"));
    assert!(reads("-v run org.gnu.sed"));
    assert!(!reads("list --app"));
    assert!(!reads("install run"));
}
