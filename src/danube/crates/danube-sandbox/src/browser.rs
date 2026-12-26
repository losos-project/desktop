//! The sandbox the whole browser runs in.
//!
//! What Danube can see: the Nix store and the system's configuration,
//! read-only; the GPU, when it can draw ([`gpu_draws`]); its own profile,
//! cache and settings directories, and Downloads, writable; the fonts,
//! themes and icons a user installs, read-only; the Wayland, PipeWire and
//! PulseAudio sockets and derisk's; the compiled filter lists; the files the
//! person chose to upload, as the document portal shows them to Danube. The
//! session bus is only available through xdg-dbus-proxy, filtered to the
//! portals, notifications and accessibility. Nothing else in the home
//! directory exists in there, so a compromised browser cannot read SSH keys
//! or other programs' data.
//!
//! The portals tell a sandboxed app by the `/.flatpak-info` file at the
//! root of whoever is on the other end of its bus connection, which is
//! the proxy ([`bus_proxy`]): with one, the file chooser hands Danube its
//! chosen files through the document portal, the one way into this
//! sandbox from outside it, instead of as paths it cannot open.
//! The key socket carries security key requests to the launcher, without
//! exposing device nodes to the browser.
//!
//! A seccomp filter refuses the system calls a browser never needs.
//! Network access is shared: it is a browser. There is no Landlock ruleset
//! here: Landlock forbids a confined process to mount or to write its
//! user namespace's `uid_map`, and WebKit builds each page's sandbox inside
//! this one with both. The page sandboxes carry the Landlock rules instead
//! ([`Plan::from_bwrap_args`]), around the web content itself.

mod gpu;
mod proxy;
mod runtime_dir;
mod syscalls;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use tracing::info;

pub use proxy::bus_proxy;
pub use syscalls::syscall_denylist;

use crate::{Access, Op, Plan, Unshare};
use gpu::gpu_draws;

/// What the browser's sandbox needs from the session it starts in.
#[derive(Clone, Debug)]
pub struct Session {
    pub home: PathBuf,
    pub runtime_dir: PathBuf,
    /// The Wayland socket's name in `runtime_dir`.
    pub wayland_display: String,
    /// The filtered session bus socket xdg-dbus-proxy listens on, bound
    /// into the sandbox as the session bus.
    pub bus_proxy: Option<PathBuf>,
    /// The socket the launcher, outside the sandbox, asks security keys
    /// through for the browser (danube-webauthn), bound in as
    /// `danube-keys`. The keys' device nodes come and go as they are
    /// plugged in, which a bind made at start cannot follow, and the whole
    /// of /dev would hand the browser every device the person may open.
    pub keys: Option<PathBuf>,
    /// Where losos-adblock compiles its lists.
    pub adblock_state: PathBuf,
    /// The document portal's view for Danube
    /// (`$XDG_RUNTIME_DIR/doc/by-app/<app id>`), shown in the sandbox as
    /// `$XDG_RUNTIME_DIR/doc`, where the file chooser's files are.
    pub documents: Option<PathBuf>,
    /// More to show read-only: the folder of a page shown as the desktop
    /// background.
    pub read_only: Vec<PathBuf>,
    /// The program (and its arguments) to run inside.
    pub program: Vec<String>,
}

fn s(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Plan {
    /// Shows `path` inside, where it is outside.
    fn bind(&mut self, path: &Path, access: Access, optional: bool) {
        self.ops.push(Op::Bind {
            src: s(path),
            dest: s(path),
            ro: access == Access::Read,
            dev: access == Access::Device,
            optional,
        });
    }
}

/// The browser's sandbox for `session`. Danube's own directories are
/// created first, so they can be bound.
#[must_use]
pub fn plan(session: &Session) -> Plan {
    plan_with_gpu(session, gpu_draws(Path::new("/dev/dri")))
}

fn plan_with_gpu(session: &Session, gpu_can_draw: bool) -> Plan {
    let home = &session.home;
    let run = &session.runtime_dir;
    let mut plan = Plan {
        // No network namespace: the network process needs the host's.
        unshare: vec![Unshare::Pid, Unshare::Ipc, Unshare::Uts],
        deny_syscalls: syscall_denylist(),
        no_inherited_fds: true,
        program: session.program.clone(),
        chdir: Some(s(home)),
        ..Plan::default()
    };

    // The system, read-only: every program and library, the configuration
    // they read (fonts, certificates, resolv.conf, time zone, passwd), the
    // GPU driver NixOS links at /run/opengl-driver, and sysfs, which Mesa
    // and libdrm read to find the GPU.
    for path in [
        "/nix/store",
        "/run/current-system",
        "/run/opengl-driver",
        "/run/opengl-driver-32",
        "/etc",
        "/sys",
        // glibc's NSS asks resolved over its Varlink socket; every name
        // still goes through the adblock forwarder.
        "/run/systemd/resolve",
        // Danube reads the compiled filter lists.
        &s(&session.adblock_state),
    ] {
        plan.bind(Path::new(path), Access::Read, true);
    }
    if gpu_can_draw {
        plan.bind(Path::new("/dev/dri"), Access::Device, true);
    } else {
        info!("the GPU cannot draw; pages render in software");
    }

    plan.ops.push(Op::Dev("/dev".into()));
    plan.ops.push(Op::Proc("/proc".into()));
    plan.ops.push(Op::Tmpfs("/tmp".into()));

    runtime_dir::bind_sockets(&mut plan, session);

    // An empty home with Danube's directories and the user's own fonts,
    // themes and icons in it.
    plan.ops.push(Op::Tmpfs(s(home)));
    for dir in [
        ".local/share/danube",
        ".cache/danube",
        ".config/danube",
        "Downloads",
    ] {
        let path = home.join(dir);
        let _ = std::fs::create_dir_all(&path);
        plan.bind(&path, Access::Write, false);
    }
    for dir in [
        ".local/share/fonts",
        ".fonts",
        ".config/fontconfig",
        ".local/share/derisk",
        ".local/share/icons",
        ".icons",
        // Theme and settings files derisk writes for other toolkits.
        ".config/derisk",
    ] {
        plan.bind(&home.join(dir), Access::Read, true);
    }
    // After the home's tmpfs, so that a folder in it shows through.
    for path in &session.read_only {
        plan.bind(path, Access::Read, true);
    }

    if let Some(keys) = &session.keys {
        let inside = run.join("danube-keys");
        plan.ops.push(Op::Bind {
            src: s(keys),
            dest: s(&inside),
            ro: false,
            dev: false,
            optional: false,
        });
        plan.env.push(("DANUBE_KEYS".into(), Some(s(&inside))));
    }

    // Marks the inside, so the browser does not try to sandbox itself again.
    plan.env.push(("DANUBE_SANDBOXED".into(), Some("1".into())));
    plan
}
