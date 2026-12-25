//! Fetched files served to sysupdate from 127.0.0.1.
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;

use crate::install::Event;
use crate::stage::Staged;

/// Fetched files served over HTTP on 127.0.0.1 for as long as
/// [`Mirror::serve`] runs.
pub struct Mirror {
    listener: TcpListener,
    files: BTreeMap<String, Staged>,
}

impl Mirror {
    /// A mirror of `files`, which answers once [`Mirror::serve`] runs.
    ///
    /// # Errors
    /// When no port on 127.0.0.1 can be listened on.
    pub fn new(files: BTreeMap<String, Staged>) -> io::Result<Self> {
        // Port 0: whichever is free. Only this machine can connect.
        let listener = TcpListener::bind("127.0.0.1:0")?;
        Ok(Mirror { listener, files })
    }

    /// The URL to give sysupdate as the transfers' source.
    ///
    /// # Errors
    /// When the socket's own address cannot be read.
    pub fn url(&self) -> io::Result<String> {
        Ok(format!("http://{}/", self.listener.local_addr()?))
    }

    /// Answers requests while `work` runs, and returns what it returned.
    /// Each connection has a thread of its own in the same scope, so the
    /// signature and a file can be fetched at once, and none outlives `work`.
    pub fn serve<T>(&self, events: &Sender<Event>, work: impl FnOnce() -> T) -> T {
        let done = AtomicBool::new(false);
        thread::scope(|scope| {
            let done = &done;
            scope.spawn(move || {
                for stream in self.listener.incoming() {
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let events = events.clone();
                    scope.spawn(move || {
                        if let Err(e) = self.answer(stream) {
                            let _ = events.send(Event::Line(format!("release mirror: {e}")));
                        }
                    });
                }
            });
            let result = work();
            done.store(true, Ordering::Release);
            // accept() blocks until someone connects; this is that someone.
            if let Ok(addr) = self.listener.local_addr() {
                let _ = TcpStream::connect(addr);
            }
            result
        })
    }

    fn answer(&self, mut stream: TcpStream) -> io::Result<()> {
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut request = String::new();
        reader.read_line(&mut request)?;
        // The rest of the header says nothing this needs; it is read so the
        // client is not cut off while still sending it.
        let mut line = String::new();
        while reader.read_line(&mut line)? > 2 {
            line.clear();
        }
        let mut words = request.split_whitespace();
        let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let file = path
            .strip_prefix('/')
            .and_then(|name| self.files.get(name))
            .filter(|_| method == "GET" || method == "HEAD");
        let Some(file) = file else {
            stream.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )?;
            return Ok(());
        };
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            file.size
        )?;
        if method == "HEAD" {
            return Ok(());
        }
        // One part after the other: sysupdate reads a split file whole.
        let copied = file
            .paths
            .iter()
            .try_for_each(|path| io::copy(&mut fs::File::open(path)?, &mut stream).map(|_| ()));
        let _ = stream.shutdown(Shutdown::Both);
        copied
    }
}
