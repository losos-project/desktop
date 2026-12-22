//! The test's end of the connection.

use std::io::{BufReader, BufWriter, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

use app_windows_protocol::secure::{Keys, Opened, Sealed};
use app_windows_protocol::{self as protocol, Hello, Message};

/// A connection to the server, as a host would make one.
pub struct Client {
    write: BufWriter<Sealed<TcpStream>>,
    read: BufReader<Opened<TcpStream>>,
}

impl Client {
    /// Connects and says hello.
    pub fn connect(address: SocketAddr) -> Result<Client, String> {
        let mut stream = TcpStream::connect(address).map_err(|e| e.to_string())?;
        let keys = Keys::call(&mut stream, "selftest").map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_millis(500)))
            .map_err(|e| e.to_string())?;
        let write = stream.try_clone().map_err(|e| e.to_string())?;
        let mut client = Client {
            write: BufWriter::new(keys.writer(write)),
            read: BufReader::new(keys.reader(stream)),
        };
        client.send(&Message::Hello(Hello {
            version: protocol::VERSION,
        }))?;
        Ok(client)
    }

    pub fn send(&mut self, message: &Message) -> Result<(), String> {
        protocol::write(&mut self.write, message)
            .and_then(|()| self.write.flush())
            .map_err(|e| e.to_string())
    }

    /// The next message, or none if nothing came in half a second.
    pub fn next(&mut self) -> Result<Option<Message>, String> {
        match protocol::read(&mut self.read) {
            Ok(m) => Ok(Some(m)),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(format!("reading from the server: {e}")),
        }
    }

    /// Waits for the server to let this client in.
    pub fn welcome(&mut self) -> Result<(), String> {
        let welcome = loop {
            match self.next()? {
                Some(Message::Welcome(w)) => break w,
                Some(Message::Error(e)) => return Err(e.message),
                _ => {}
            }
        };
        println!(
            "welcome: {} running {}, {} encoder",
            welcome.name, welcome.system, welcome.encoder
        );
        Ok(())
    }

    /// Asks for the apps, prints some and saves them all to `apps.json`.
    pub fn apps(&mut self, out: &Path) -> Result<(), String> {
        self.send(&Message::ListApps)?;
        let apps = loop {
            if let Some(Message::Apps(a)) = self.next()? {
                break a;
            }
        };
        let with_icon = apps.iter().filter(|a| a.icon.is_some()).count();
        println!("{} apps, {with_icon} with an icon", apps.len());
        for app in apps.iter().take(8) {
            println!("  {} ({})", app.name, app.id);
        }
        let listing: Vec<_> = apps
            .iter()
            .map(|a| serde_json::json!({"id": a.id, "name": a.name, "icon": a.icon.is_some()}))
            .collect();
        let json = serde_json::to_string_pretty(&listing).map_err(|e| e.to_string())?;
        std::fs::write(out.join("apps.json"), json).map_err(|e| e.to_string())?;
        if apps.is_empty() {
            return Err("Windows listed no apps".into());
        }
        Ok(())
    }
}
