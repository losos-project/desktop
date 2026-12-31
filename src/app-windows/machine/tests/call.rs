//! This PC's half against a made-up machine at the same kind of socket.

use std::{
    fs,
    io::{BufRead as _, BufReader, Write as _},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

use app_windows_files::{Client, Server};
use app_windows_machine::{Call, Machine};
use app_windows_protocol::{self as protocol, AppInfo, ErrorMessage, FileSaved, Message};

/// A folder for a machine's sockets, gone when the test is.
struct Sockets(PathBuf);

impl Sockets {
    fn new(test: &str) -> Self {
        let name = format!("app-windows-machine-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn machine(&self) -> Machine {
        Machine::new("Ubuntu", "no-such.service", &self.0)
    }

    /// Takes one connection, as vhost-device-vsock does, and has `serve`
    /// answer it.
    fn serve(&self, serve: fn(BufReader<UnixStream>)) -> JoinHandle<()> {
        let listener = UnixListener::bind(self.machine().door()).unwrap();
        thread::spawn(move || {
            let mut stream = BufReader::new(listener.accept().unwrap().0);
            let mut line = String::new();
            stream.read_line(&mut line).unwrap();
            assert_eq!(line, "CONNECT 7355\n");
            stream.get_mut().write_all(b"OK 1024\n").unwrap();
            serve(stream);
        })
    }

    fn package(&self) -> PathBuf {
        let package = self.0.join("tool.deb");
        fs::write(&package, vec![7; 3_000_000]).unwrap();
        package
    }
}

impl Drop for Sockets {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn say(stream: &mut BufReader<UnixStream>, message: &Message) {
    protocol::write(stream.get_mut(), message).unwrap();
}

#[test]
fn a_machine_that_is_off_does_not_answer() {
    let sockets = Sockets::new("off");
    assert!(!sockets.machine().answers());
}

#[test]
fn a_package_arrives_whole_and_the_new_app_is_listed() {
    let sockets = Sockets::new("package");
    let served = sockets.serve(|mut stream| {
        let mut data = Vec::new();
        loop {
            match protocol::read(&mut stream).unwrap() {
                Message::FileStart(start) => {
                    assert_eq!((start.name.as_str(), start.size), ("tool.deb", 3_000_000));
                    assert!(start.open);
                }
                Message::FileData(piece) => data.extend(piece.data),
                Message::FileEnd(end) => {
                    assert!(data.len() == 3_000_000 && data.iter().all(|byte| *byte == 7));
                    let saved = FileSaved {
                        file: end.file,
                        path: "/var/tmp/tool.deb".to_owned(),
                        opened: true,
                    };
                    say(&mut stream, &Message::FileSaved(saved));
                }
                Message::ListApps => break,
                other => panic!("{other:?}"),
            }
        }
        let tool = AppInfo {
            id: "tool".to_owned(),
            name: "Tool".to_owned(),
            icon: None,
            opens: Vec::new(),
        };
        say(&mut stream, &Message::Apps(vec![tool]));
    });
    let mut call = Call::to(&sockets.machine()).unwrap();
    call.install(&sockets.package()).unwrap();
    assert_eq!(call.apps().unwrap()[0].id, "tool");
    served.join().unwrap();
}

#[test]
fn a_machine_that_refuses_says_why_also_half_way() {
    let refuse = |mut stream: BufReader<UnixStream>| {
        protocol::read(&mut stream).unwrap();
        let message = "Its disk is full".to_owned();
        say(&mut stream, &Message::Error(ErrorMessage { message }));
        // The rest of the file finds nobody.
        while protocol::read(&mut stream).is_ok() {}
    };
    let sockets = Sockets::new("refused");
    let served = sockets.serve(refuse);
    let mut call = Call::to(&sockets.machine()).unwrap();
    let why = call.install(&sockets.package()).unwrap_err();
    assert_eq!(why.to_string(), "Its disk is full");
    drop(call);
    served.join().unwrap();
    fs::remove_file(sockets.machine().door()).unwrap();

    let served = sockets.serve(refuse);
    let call = Call::to(&sockets.machine()).unwrap();
    let why = call.run("missing", None, 1).unwrap_err();
    assert_eq!(why.to_string(), "Its disk is full");
    served.join().unwrap();
}

#[test]
fn its_files_come_over_a_connection_of_their_own() {
    let sockets = Sockets::new("files");
    let served = sockets.serve(|mut stream| {
        assert_eq!(protocol::read(&mut stream).unwrap(), Message::Files);
        // What it has read ahead is the first of the questions.
        let answers = stream.get_ref().try_clone().unwrap();
        Server::serve(stream, answers).unwrap();
    });
    let files = Call::to(&sockets.machine()).unwrap().files().unwrap();
    assert!(Client::new(&files, &files).home().is_ok());
    drop(files);
    served.join().unwrap();
}

#[test]
fn a_file_that_is_missing_is_no_package() {
    let sockets = Sockets::new("missing");
    let served = sockets.serve(|_| {});
    let mut call = Call::to(&sockets.machine()).unwrap();
    assert!(call.install(Path::new("/nowhere.deb")).is_err());
    served.join().unwrap();
}
