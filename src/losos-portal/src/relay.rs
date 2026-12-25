//! `losos-portal relay`, on the host as root: the one way to the portal
//! machine, for the host's apps over a socket and for every machine's over
//! vsock.
//!
//! It knows who asks from the connection itself: a machine by the vsock
//! address libvirt gave it, the host's apps by their uid, which must be the
//! person whose session is in front. A machine that belongs to one person,
//! as pm's per-person machines do (`<pm:person>` in its libvirt metadata),
//! is heard only while that person is in front. It starts the portal machine for that
//! person when it is not running, with their home and their drives shared
//! into it, and stops it once nothing has asked for a while. And it keeps
//! the only record of which files each person picked for which machine
//! ([`Grants`]):
//! a machine may fetch those and write them back, and nothing else. A
//! folder picked for it counts with everything under it, so a machine may
//! write, add and remove files there, never above it.

use std::io::{self, BufRead, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use miette::{Context, IntoDiagnostic, Result};
use tracing::{debug, info, warn};
use vsock::{VsockListener, VMADDR_CID_ANY};

use crate::grants::{Grants, Holder};
use crate::machines::Machine;
use crate::picture::Picture;
use crate::slots::{Shares, Slots};
use crate::{
    connect_privileged, expect_frame, read_frame, read_json, receive_stream, safe_name,
    send_stream, write_frame, write_json, Body, Person, Reply, Request, CLOSE, PORTAL_CID,
    RELAY_PORT, RELAY_SOCKET, SERVE_PORT,
};

/// Where the relay keeps what it must not forget across a restart: the
/// files each machine was given.
const GRANTS: &str = "/run/losos-portal/grants.json";
/// What the portal machine is told about the person it runs for.
const PERSON_DIR: &str = "/run/losos-portal/person";

pub struct Config {
    /// The portal machine's name, whose unit is
    /// `losos-service-machine-<name>.service`.
    pub machine: String,
    /// How long it runs with nothing asked of it before it is stopped.
    pub idle: Duration,
    /// How long it may take to boot, from being started to answering.
    pub boot: Duration,
}

/// Who is asking.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Caller {
    /// An app on the host, run by the person in front.
    Host,
    /// A machine libvirt runs.
    Machine(Machine),
    /// The portal machine itself, for the screen.
    Portal,
}

impl Caller {
    fn name(&self) -> &str {
        match self {
            Caller::Host => "host",
            Caller::Machine(machine) => &machine.name,
            Caller::Portal => "portal",
        }
    }
}

struct Relay {
    config: Config,
    grants: Grants,
    /// Requests the portal machine is answering now; it is never stopped
    /// under one.
    busy: AtomicUsize,
    last: Mutex<Instant>,
    /// One start at a time.
    starting: Mutex<()>,
}

/// Counts a request as running for as long as it lives.
struct Busy<'a>(&'a Relay);

impl<'a> Busy<'a> {
    fn new(relay: &'a Relay) -> Busy<'a> {
        relay.busy.fetch_add(1, Ordering::SeqCst);
        Busy(relay)
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        *self.0.last.lock().unwrap() = Instant::now();
        self.0.busy.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn run(config: Config) -> Result<()> {
    let relay = Relay {
        config,
        grants: Grants::open(Path::new(GRANTS)),
        busy: AtomicUsize::new(0),
        last: Mutex::new(Instant::now()),
        starting: Mutex::new(()),
    };

    let _ = std::fs::remove_file(RELAY_SOCKET);
    let local = UnixListener::bind(RELAY_SOCKET)
        .into_diagnostic()
        .wrap_err_with(|| format!("listening on {RELAY_SOCKET}"))?;
    // Any account may connect; who it is decides what it gets.
    std::fs::set_permissions(RELAY_SOCKET, std::fs::Permissions::from_mode(0o666))
        .into_diagnostic()?;
    let machines = VsockListener::bind_with_cid_port(VMADDR_CID_ANY, RELAY_PORT)
        .into_diagnostic()
        .wrap_err_with(|| format!("listening on vsock port {RELAY_PORT}"))?;
    info!(
        port = RELAY_PORT,
        socket = RELAY_SOCKET,
        "relaying portal requests"
    );

    // Connections being served: a peer that opens them without end gets no
    // more threads than this, and a machine only a small part of them. The
    // host's own dialogs have places no machine can take.
    let own = Slots::new(64);
    let slots = Slots::new(128);
    let shares = Shares::new(16);
    thread::scope(|scope| {
        let (relay, own, slots) = (&relay, &own, &slots);
        scope.spawn(move || relay.idle());
        scope.spawn(move || {
            for stream in local.incoming() {
                let Ok(stream) = stream else { continue };
                let Some(slot) = own.take() else {
                    warn!("refused: too many connections");
                    continue;
                };
                scope.spawn(move || {
                    let _slot = slot;
                    let caller = match peer_uid(&stream) {
                        Ok(uid) if active_person().is_some_and(|p| p.uid == uid) => Caller::Host,
                        Ok(uid) => {
                            warn!(uid, "refused: not the person in front");
                            return;
                        }
                        Err(e) => {
                            warn!(error = %e, "refused: no peer credentials");
                            return;
                        }
                    };
                    let Ok(uid) = peer_uid(&stream) else { return };
                    if let Err(e) = relay.one(caller, Bound::Uid(uid), stream) {
                        debug!(error = %e, "host request");
                    }
                });
            }
        });
        for stream in machines.incoming() {
            let Ok(stream) = stream else { continue };
            let cid = match stream.peer_addr() {
                Ok(peer) => peer.cid(),
                Err(e) => {
                    warn!(error = %e, "refused: no peer address");
                    continue;
                }
            };
            let (Some(share), Some(slot)) = (shares.take(cid), slots.take()) else {
                warn!(cid, "refused: too many connections");
                continue;
            };
            scope.spawn(move || {
                let _slots = (share, slot);
                let mut bound = Bound::Anyone;
                let caller = match cid {
                    PORTAL_CID => Caller::Portal,
                    cid => match Machine::at(cid) {
                        Some(found) if found.name != relay.config.machine => {
                            if let Some(owner) = &found.person {
                                if active_person().is_none_or(|p| &p.name != owner) {
                                    warn!(machine = %found.name, %owner, "refused: its person is not in front");
                                    return;
                                }
                                bound = Bound::Owner(owner.clone());
                            }
                            Caller::Machine(found)
                        }
                        _ => {
                            warn!(cid, "refused: no machine has this address");
                            return;
                        }
                    },
                };
                if let Err(e) = relay.one(caller, bound, stream) {
                    debug!(error = %e, "machine request");
                }
            });
        }
    });
    Ok(())
}

/// Whom a connection was let in for. The person in front may change
/// while it waits to be read, and then it is no one's to serve.
enum Bound {
    /// The person with this uid, for a host process.
    Uid(u32),
    /// The person a machine was made for.
    Owner(String),
    /// A machine that belongs to no one in particular.
    Anyone,
}

impl Bound {
    fn holds(&self, person: &Person) -> bool {
        match self {
            Bound::Uid(uid) => person.uid == *uid,
            Bound::Owner(name) => &person.name == name,
            Bound::Anyone => true,
        }
    }
}

/// A stream either listener gives.
trait Stream: Read + Write + Send + Sized + 'static {
    fn try_clone(&self) -> io::Result<Self>;
    fn shutdown(&self);
    /// How long a read waits; `None` for as long as it takes.
    fn wait_at_most(&self, time: Option<Duration>);
}

impl Stream for UnixStream {
    fn try_clone(&self) -> io::Result<Self> {
        UnixStream::try_clone(self)
    }
    fn shutdown(&self) {
        let _ = UnixStream::shutdown(self, std::net::Shutdown::Both);
    }
    fn wait_at_most(&self, time: Option<Duration>) {
        let _ = self.set_read_timeout(time);
    }
}

impl Stream for vsock::VsockStream {
    fn try_clone(&self) -> io::Result<Self> {
        vsock::VsockStream::try_clone(self)
    }
    fn shutdown(&self) {
        let _ = vsock::VsockStream::shutdown(self, std::net::Shutdown::Both);
    }
    fn wait_at_most(&self, time: Option<Duration>) {
        let _ = self.set_read_timeout(time);
    }
}

impl Relay {
    fn one(&self, caller: Caller, bound: Bound, mut stream: impl Stream) -> io::Result<()> {
        // A request that does not come is not waited for, and one that
        // comes is the business of whoever the connection was let in for.
        stream.wait_at_most(Some(Duration::from_secs(30)));
        let request: Request = read_json(&mut stream)?;
        // A call's body is a part of the request, and comes with it.
        if !matches!(request, Request::Call { .. }) {
            stream.wait_at_most(None);
        }
        let person = match active_person() {
            Some(person) if bound.holds(&person) => person,
            Some(_) => {
                return write_json(
                    &mut stream,
                    &Reply::failed("the person in front has changed"),
                );
            }
            None => {
                return write_json(&mut stream, &Reply::failed("nobody is signed in"));
            }
        };
        match (&caller, request) {
            (
                Caller::Host | Caller::Machine(_),
                Request::Call {
                    interface,
                    method,
                    signature,
                    ..
                },
            ) => {
                let body = Body {
                    signature,
                    bytes: expect_frame(&mut stream)?,
                };
                stream.wait_at_most(None);
                self.call(&caller, &person, &interface, &method, body, stream)
            }
            (Caller::Machine(machine), Request::Fetch { path }) => {
                let (holder, path) = (person.holds(machine), PathBuf::from(path));
                if !self.grants.allowed(holder, &path, |a| a.read) {
                    warn!(machine = %machine.name, path = %path.display(), "fetch refused");
                    return write_json(
                        &mut stream,
                        &Reply::failed("not a file picked for this machine"),
                    );
                }
                self.fetch(&person, &["read".as_ref(), path.as_os_str()], &mut stream)
            }
            (Caller::Machine(machine), Request::Store { path }) => {
                let (holder, path) = (person.holds(machine), PathBuf::from(path));
                if !self.grants.allowed(holder, &path, |a| a.write) {
                    warn!(machine = %machine.name, path = %path.display(), "store refused");
                    // Read and drop what was sent, so the caller hears why.
                    receive_stream(&mut stream, &mut io::sink())?;
                    return write_json(
                        &mut stream,
                        &Reply::failed("not a file picked for this machine to write"),
                    );
                }
                info!(machine = %machine.name, path = %path.display(), "written back");
                let reply = store(&person, &["write".as_ref(), path.as_os_str()], &mut stream);
                write_json(&mut stream, &reply)
            }
            (Caller::Machine(machine), Request::Remove { path }) => {
                let (holder, path) = (person.holds(machine), PathBuf::from(path));
                // Only under a folder picked for it, never the folder
                // itself or a file picked alone.
                if !self.grants.under_tree(holder, &path, |a| a.write) {
                    warn!(machine = %machine.name, path = %path.display(), "remove refused");
                    return write_json(
                        &mut stream,
                        &Reply::failed("not in a folder picked for this machine"),
                    );
                }
                info!(machine = %machine.name, path = %path.display(), "removed");
                let removed = as_person(&person, &["remove".as_ref(), path.as_os_str()])
                    .stdin(Stdio::null())
                    .status();
                let reply = match removed {
                    Ok(status) if status.success() => Reply::ok(),
                    _ => Reply::failed(format!("cannot remove {}", path.display())),
                };
                write_json(&mut stream, &reply)
            }
            (Caller::Machine(machine), Request::Upload { name }) => {
                let name = safe_name(&name);
                let mut reply = store(
                    &person,
                    &["upload".as_ref(), machine.name.as_ref(), name.as_ref()],
                    &mut stream,
                );
                if reply.ok {
                    let path = Picture::uploads(&person.home, &machine.name).join(name);
                    reply.path = Some(path.to_string_lossy().into_owned());
                }
                write_json(&mut stream, &reply)
            }
            (Caller::Portal, Request::Screenshot) => {
                self.fetch(&person, &["screenshot".as_ref()], &mut stream)
            }
            (caller, request) => {
                warn!(caller = caller.name(), ?request, "refused");
                write_json(&mut stream, &Reply::failed("not allowed from here"))
            }
        }
    }

    fn call(
        &self,
        caller: &Caller,
        person: &Person,
        interface: &str,
        method: &str,
        body: Body,
        mut stream: impl Stream,
    ) -> io::Result<()> {
        let _busy = Busy::new(self);
        let mut portal = match self.portal(person) {
            Ok(portal) => portal,
            Err(e) => {
                warn!(error = %e, "the portal machine is not answering");
                return write_json(
                    &mut stream,
                    &Reply::failed(format!("the portal machine is not answering: {e}")),
                );
            }
        };
        write_json(
            &mut portal,
            &Request::Call {
                interface: interface.to_owned(),
                method: method.to_owned(),
                signature: body.signature.clone(),
                caller: match caller {
                    Caller::Machine(machine) => Some(machine.name.clone()),
                    _ => None,
                },
            },
        )?;
        write_frame(&mut portal, &body.bytes)?;

        self.answer(caller, person, interface, portal, &mut stream)
    }

    /// Passes the portal machine's answer on to the caller, and ends both
    /// connections.
    fn answer<S: Stream, P: Stream>(
        &self,
        caller: &Caller,
        person: &Person,
        interface: &str,
        mut portal: P,
        stream: &mut S,
    ) -> io::Result<()> {
        // The caller withdraws the request with `close`, or by going away.
        let mut from_caller = stream.try_clone()?;
        let mut to_portal = portal.try_clone()?;
        thread::spawn(move || {
            let frame = read_frame(&mut from_caller);
            if !matches!(frame, Ok(Some(ref f)) if f != CLOSE) {
                let _ = write_frame(&mut to_portal, CLOSE);
            }
        });
        let answered = self.pass_on(caller, person, interface, &mut portal, stream);
        // Ends the thread that waits for the caller to withdraw as well,
        // which would hold both connections for as long as the caller likes.
        stream.shutdown();
        portal.shutdown();
        answered
    }

    fn pass_on(
        &self,
        caller: &Caller,
        person: &Person,
        interface: &str,
        portal: &mut impl Stream,
        stream: &mut impl Stream,
    ) -> io::Result<()> {
        let reply: Reply = read_json(portal)?;
        if !reply.ok {
            return write_json(stream, &reply);
        }
        let body = Body {
            signature: reply.signature.clone().unwrap_or_default(),
            bytes: expect_frame(portal)?,
        };
        if let Caller::Machine(machine) = caller {
            self.grants.grant(person.holds(machine), interface, &body);
        }
        write_json(stream, &reply)?;
        write_frame(stream, &body.bytes)
    }

    /// Runs a helper as the person and passes on what it prints: its
    /// first line, the kind, and then its bytes.
    fn fetch(
        &self,
        person: &Person,
        args: &[&std::ffi::OsStr],
        stream: &mut impl Stream,
    ) -> io::Result<()> {
        let mut child = match as_person(person, args).stdout(Stdio::piped()).spawn() {
            Ok(child) => child,
            Err(e) => return write_json(stream, &Reply::failed(e)),
        };
        let mut out = io::BufReader::new(child.stdout.take().unwrap());
        let mut kind = String::new();
        out.read_line(&mut kind)?;
        let kind = kind.trim();
        if !matches!(kind, "file" | "dir") {
            let _ = child.wait();
            return write_json(stream, &Reply::failed("cannot read it"));
        }
        write_json(
            stream,
            &Reply {
                kind: Some(kind.to_owned()),
                ..Reply::ok()
            },
        )?;
        send_stream(stream, &mut out)?;
        let _ = child.wait();
        Ok(())
    }

    /// A connection to the portal machine, started for `person` first if it
    /// is not running for them.
    fn portal(&self, person: &Person) -> io::Result<vsock::VsockStream> {
        {
            let _one = self.starting.lock().unwrap();
            let unit = self.unit();
            let running = systemctl(&["is-active", "--quiet", &unit]);
            let ours = std::fs::read_to_string(Path::new(PERSON_DIR).join("person"))
                .is_ok_and(|line| line == person_line(person));
            if running && !ours {
                info!(person = %person.name, "the portal machine is someone else's; starting it again");
                systemctl(&["stop", &unit]);
            }
            if !running || !ours {
                self.prepare(person)?;
                info!(person = %person.name, "starting the portal machine");
                if !systemctl(&["start", &unit]) {
                    return Err(io::Error::other(format!("{unit} did not start")));
                }
            }
        }
        // It may still be booting: try until it answers.
        let deadline = Instant::now() + self.config.boot;
        loop {
            match connect_privileged(PORTAL_CID, SERVE_PORT) {
                Ok(stream) => return Ok(stream),
                Err(e) if Instant::now() < deadline => {
                    debug!(error = %e, "waiting for the portal machine");
                    thread::sleep(Duration::from_millis(250));
                }
                Err(e) => return Err(e),
            }
        }
    }

    fn unit(&self) -> String {
        format!("losos-service-machine-{}.service", self.config.machine)
    }

    /// What the machine needs for `person`: who they are, and their home
    /// and drives shared into it at the same paths as here.
    fn prepare(&self, person: &Person) -> io::Result<()> {
        std::fs::create_dir_all(PERSON_DIR)?;
        std::fs::write(Path::new(PERSON_DIR).join("person"), person_line(person))?;
        let media = Path::new("/run/media").join(&person.name);
        // Root's, for the person to go through and not to change, as root
        // mounts drives in it by their path. Set each time: udisks may have
        // made it, readable by an ACL that the portal machine does not see.
        std::fs::create_dir_all(&media)?;
        std::os::unix::fs::chown(&media, Some(0), Some(person.gid))?;
        std::fs::set_permissions(&media, std::fs::Permissions::from_mode(0o750))?;
        let devices = Path::new("/run/losos-service-machines")
            .join(&self.config.machine)
            .join("devices");
        std::fs::create_dir_all(&devices)?;
        std::fs::write(
            devices.join("portal-person.xml"),
            format!(
                "<filesystem type='mount' accessmode='squash'>\n  <source dir='{PERSON_DIR}'/>\n  <target dir='person'/>\n  <readonly/>\n</filesystem>\n"
            ),
        )?;
        for (tag, dir) in [("home", person.home.as_path()), ("media", media.as_path())] {
            std::fs::write(
                devices.join(format!("portal-{tag}.xml")),
                format!(
                    "<filesystem type='mount' accessmode='passthrough'>\n  <driver type='virtiofs'/>\n  <source dir='{}'/>\n  <target dir='{tag}'/>\n</filesystem>\n",
                    xml_escape(&dir.to_string_lossy())
                ),
            )?;
        }
        Ok(())
    }

    /// Stops the machine once it has had nothing to do for the idle time.
    fn idle(&self) {
        loop {
            thread::sleep(Duration::from_secs(15));
            if self.busy.load(Ordering::SeqCst) > 0
                || self.last.lock().unwrap().elapsed() < self.config.idle
            {
                continue;
            }
            let _one = self.starting.lock().unwrap();
            let unit = self.unit();
            if systemctl(&["is-active", "--quiet", &unit]) && self.busy.load(Ordering::SeqCst) == 0
            {
                info!("the portal machine is idle; stopping it");
                systemctl(&["stop", &unit]);
            }
        }
    }
}

/// Hands what the caller sends to the helper `args` name, as the person.
fn store(person: &Person, args: &[&std::ffi::OsStr], stream: &mut impl Read) -> Reply {
    let child = as_person(person, args).stdin(Stdio::piped()).spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(e) => {
            let _ = receive_stream(stream, &mut io::sink());
            return Reply::failed(e);
        }
    };
    let sent = receive_stream(stream, child.stdin.as_mut().unwrap());
    // A transfer that broke off is not the file: the helper is stopped
    // before it can put what it got over the one that is there.
    if sent.is_err() {
        let _ = child.kill();
    }
    drop(child.stdin.take());
    match (sent, child.wait()) {
        (Ok(_), Ok(status)) if status.success() => Reply::ok(),
        (Err(e), _) => Reply::failed(e),
        _ => Reply::failed("cannot write it"),
    }
}

/// This program, run as `person` with nothing of root's: their uid, gid
/// and groups, and an environment of their own.
fn as_person(person: &Person, args: &[&std::ffi::OsStr]) -> Command {
    let mut command =
        Command::new(std::env::current_exe().unwrap_or_else(|_| "losos-portal".into()));
    command
        .args(args)
        .env_clear()
        .env("HOME", &person.home)
        .env("USER", &person.name)
        .env("XDG_RUNTIME_DIR", format!("/run/user/{}", person.uid))
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .current_dir("/");
    let (uid, gid, groups) = (person.uid, person.gid, person.groups());
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::setgroups(groups.len(), groups.as_ptr()) != 0
                || libc::setgid(gid) != 0
                || libc::setuid(uid) != 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command
}

/// The person file's one line: `name:uid:gid:gecos:home`.
fn person_line(person: &Person) -> String {
    format!(
        "{}:{}:{}:{}:{}\n",
        person.name,
        person.uid,
        person.gid,
        person.gecos.replace([':', '\n'], " "),
        person.home.display()
    )
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}

fn systemctl(args: &[&str]) -> bool {
    Command::new("systemctl")
        .args(args)
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The person whose session is in front, on seat0.
pub fn active_person() -> Option<Person> {
    let output = |args: &[&str]| -> Option<String> {
        let out = Command::new("loginctl").args(args).output().ok()?;
        let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
        (out.status.success() && !text.is_empty()).then_some(text)
    };
    let session = output(&["show-seat", "seat0", "-p", "ActiveSession", "--value"])?;
    let name = output(&["show-session", &session, "-p", "Name", "--value"])?;
    Person::named(&name)
}

fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: cred and len are valid for writes of the sizes given.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(cred.uid)
}

impl Person {
    /// This person's side of a grant to `machine`.
    fn holds<'a>(&self, machine: &'a Machine) -> Holder<'a> {
        Holder {
            person: self.uid,
            machine: &machine.uuid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> Person {
        Person {
            name: "alice".into(),
            uid: 1000,
            gid: 100,
            home: "/home/alice".into(),
            gecos: "Alice: B\nC".into(),
        }
    }

    #[test]
    fn the_person_line_has_no_stray_separators() {
        assert_eq!(
            person_line(&person()),
            "alice:1000:100:Alice  B C:/home/alice\n"
        );
    }

    #[test]
    fn an_answered_caller_that_stays_holds_nothing() {
        let (mut stream, mut caller) = UnixStream::pair().unwrap();
        let (portal, mut machine) = UnixStream::pair().unwrap();
        let relay = Relay {
            config: Config {
                machine: "sys-portal".into(),
                idle: Duration::ZERO,
                boot: Duration::ZERO,
            },
            grants: Grants::open(Path::new("/nonexistent")),
            busy: AtomicUsize::new(0),
            last: Mutex::new(Instant::now()),
            starting: Mutex::new(()),
        };
        write_json(&mut machine, &Reply::failed("no")).unwrap();
        relay
            .answer(&Caller::Host, &person(), "", portal, &mut stream)
            .unwrap();
        assert!(!read_json::<Reply>(&mut caller).unwrap().ok);
        // Both connections are over while the caller still holds its own.
        assert_eq!(caller.read(&mut [0]).unwrap(), 0);
        machine.read_to_end(&mut Vec::new()).unwrap();
    }
}
