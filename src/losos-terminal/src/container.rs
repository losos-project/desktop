//! The container, from the computer's side.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Child, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use miette::{Context, IntoDiagnostic, Result, bail};

use crate::person::Person;
use crate::place::Folder;
use crate::tool::Tool;
use crate::visitors::Way;

/// Linux namespaces, made as the person and without any other rights. It
/// ends when this is dropped, however that comes about.
#[derive(Debug)]
pub struct Container {
    way: Way,
    inside: BufReader<UnixStream>,
    program: Child,
}

/// The computer's own resolver is out of the container's reach, so `pasta`
/// has an address for it, as it has for apps (`src/losos-app-machine`).
struct Resolver;

impl Resolver {
    const fn address() -> &'static str {
        "10.0.2.3"
    }

    const fn options() -> [&'static str; 10] {
        [
            "--map-guest-addr",
            "none",
            "--map-host-loopback",
            "none",
            "--dns",
            Self::address(),
            "--dns-forward",
            Self::address(),
            "--dns-host",
            "127.0.0.53",
        ]
    }
}

impl Container {
    pub fn start(person: &Person, folder: &Folder) -> Result<Self> {
        Self::own_files(person, folder)?;
        let door = UnixListener::bind(folder.start()).into_diagnostic()?;
        door.set_nonblocking(true).into_diagnostic()?;
        let mut program = Tool::Unshare
            .command()?
            .args(["--user", "--map-root-user", "--net", "--mount", "--ipc"])
            .args(["--uts", "--pid", "--fork", "--kill-child", "--"])
            .arg(std::env::current_exe().into_diagnostic()?)
            .arg("inside")
            .args([person.uid().to_string(), person.gid().to_string()])
            .stdin(Stdio::null())
            .spawn()
            .into_diagnostic()
            .wrap_err("starting the container")?;
        let inside = Self::accept(&door, &mut program)?;
        let mut inside = BufReader::new(inside);
        let first = Self::number(&mut inside)?;
        Self::network(first)?;
        inside.get_ref().write_all(&[0]).into_diagnostic()?;
        let holder = Self::number(&mut inside).wrap_err("the container did not start")?;
        Ok(Self {
            way: Way::new(first, holder),
            inside,
            program,
        })
    }

    fn number(inside: &mut BufReader<UnixStream>) -> Result<u32> {
        let mut line = String::new();
        inside.read_line(&mut line).into_diagnostic()?;
        line.trim().parse().into_diagnostic()
    }

    pub const fn way(&self) -> Way {
        self.way
    }

    /// Waits until nothing runs in it. An error, when it has ended.
    pub fn idle(&mut self) -> std::io::Result<()> {
        self.inside.read_exact(&mut [0])
    }

    fn own_files(person: &Person, folder: &Folder) -> Result<()> {
        let own = folder.own();
        std::fs::create_dir_all(&own).into_diagnostic()?;
        let line = person.line()?;
        let name = line.split(':').next().unwrap_or("user");
        let nobody = "nobody:x:65534:65534::/var/empty:/bin/false";
        let users = format!("root:x:0:0::/:/bin/sh\n{line}\n{nobody}\n");
        let groups = format!("root:x:0:\n{name}:x:{}:\nnogroup:x:65534:\n", person.gid());
        let resolver = format!("nameserver {}\n", Resolver::address());
        for (file, text) in [
            ("passwd", users),
            ("group", groups),
            ("resolv.conf", resolver),
        ] {
            std::fs::write(own.join(file), text).into_diagnostic()?;
        }
        Ok(())
    }

    fn accept(door: &UnixListener, program: &mut Child) -> Result<UnixStream> {
        let started = Instant::now();
        loop {
            if let Ok((inside, _)) = door.accept() {
                inside.set_nonblocking(false).into_diagnostic()?;
                return Ok(inside);
            }
            if let Some(status) = program.try_wait().into_diagnostic()? {
                bail!("the container did not start: {status}");
            }
            if started.elapsed() > Duration::from_mins(1) {
                bail!("the container does not start");
            }
            sleep(Duration::from_millis(1));
        }
    }

    /// Gives it the internet and the local network, and nothing that listens
    /// on this computer. `pasta` ends with it.
    fn network(first: u32) -> Result<()> {
        let status = Tool::Pasta
            .command()?
            .args(["--config-net", "--quiet", "--no-map-gw"])
            // A server that listens in there is at the same port here, for a
            // browser, and is not on the network. Nothing goes the other way.
            .args(["-t", "127.0.0.1/auto", "--host-lo-to-ns-lo", "-u", "none"])
            .args(["-T", "none", "-U", "none"])
            .args(Resolver::options())
            .arg(first.to_string())
            .stdin(Stdio::null())
            .status()
            .into_diagnostic()
            .wrap_err("starting pasta")?;
        if !status.success() {
            // A computer without any network has a terminal all the same.
            tracing::warn!(%status, "the terminal has no network");
        }
        Ok(())
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let _ = self.inside.get_ref().shutdown(std::net::Shutdown::Both);
        let _ = self.program.wait();
    }
}
