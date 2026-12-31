use std::{
    io::{BufReader, BufWriter, Write as _},
    net::{SocketAddr, TcpListener},
    thread,
};

use app_trial::seen::{Outcome, Seen};
use app_windows_protocol::{
    self as protocol, AppInfo, Message, VERSION, Video, Welcome, WindowInfo, WindowKind, WindowRef,
    secure::Keys,
};

use super::Watching;
use crate::{client::Client, entry::Entry, picture};

/// A server with one app, which does the same at each start.
struct Pretended {
    says: Vec<Message>,
}

impl Pretended {
    fn window(window: u32, app: &str) -> Message {
        Message::WindowOpened(WindowInfo {
            window,
            app: app.to_owned(),
            title: format!("window {window}"),
            x: 0.0,
            y: 0.0,
            width: 320.0,
            height: 240.0,
            scale: 1.0,
            kind: WindowKind::Normal,
            parent: None,
        })
    }

    fn video(window: u32, drawn: bool) -> Message {
        Message::Video(Video {
            window,
            width: 320,
            height: 240,
            keyframe: true,
            micros: 0,
            data: picture::tests::Video::of(drawn),
        })
    }

    /// Serves one connection, and tells where.
    fn start(self) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("a client");
            let keys = Keys::answer(&mut stream, "secret").expect("the secret");
            let mut write = BufWriter::new(keys.writer(stream.try_clone().expect("a stream")));
            let mut read = BufReader::new(keys.reader(stream));
            let mut say = |message: &Message| {
                protocol::write(&mut write, message).expect("a client that reads");
                write.flush().expect("a client that reads");
            };
            while let Ok(message) = protocol::read(&mut read) {
                match message {
                    Message::Hello(_) => say(&Message::Welcome(Welcome {
                        version: VERSION,
                        name: "pretended".to_owned(),
                        system: "none".to_owned(),
                        missing: Vec::new(),
                        encoder: String::new(),
                    })),
                    Message::Watch => say(&Self::window(1, "other")),
                    Message::Launch(_) => self.says.iter().for_each(&mut say),
                    _ => {}
                }
            }
        });
        address
    }

    fn seen(says: Vec<Message>) -> Seen {
        let address = Self { says }.start();
        let mut client = Client::connect(address, "secret").expect("a server");
        let app = AppInfo {
            id: "app".to_owned(),
            name: "App".to_owned(),
            icon: None,
            opens: Vec::new(),
        };
        let entry = Entry::named(&[app], "App").expect("the app");
        let out = std::env::temp_dir();
        Watching::over(&mut client, &|app| app == "system", &entry, &out).expect("a result")
    }
}

#[test]
fn a_drawn_window_that_stays_is_an_open_app() {
    let says = vec![Pretended::window(2, "app"), Pretended::video(2, true)];
    assert_eq!(Pretended::seen(says).outcome(), Outcome::Opened);
}

#[test]
fn a_window_of_another_app_or_the_system_is_none() {
    let says = vec![
        Pretended::video(1, true),
        Pretended::window(3, "system"),
        Pretended::video(3, true),
    ];
    assert_eq!(Pretended::seen(says).outcome(), Outcome::NoWindow);
}

#[test]
fn an_empty_window_and_a_closed_one_are_told_apart() {
    let empty = vec![Pretended::window(2, "app"), Pretended::video(2, false)];
    let empty = thread::spawn(|| Pretended::seen(empty).outcome());
    let closed = vec![
        Pretended::window(2, "app"),
        Pretended::video(2, true),
        Message::WindowClosed(WindowRef { window: 2 }),
    ];
    assert_eq!(Pretended::seen(closed).outcome(), Outcome::Ended);
    assert_eq!(empty.join().ok(), Some(Outcome::Empty));
}
