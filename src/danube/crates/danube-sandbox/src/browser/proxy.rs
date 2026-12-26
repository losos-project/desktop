//! The sandbox xdg-dbus-proxy filters the session bus from.

use std::path::Path;

use super::{s, syscall_denylist};
use crate::{Op, Plan, Unshare};

/// The sandbox xdg-dbus-proxy runs in: the Nix store to run from, the
/// runtime directory (the session bus and the proxy's own socket) and
/// `bus_dir` when the bus is elsewhere, and `/.flatpak-info` saying
/// `app_info`, which the portals read through the proxy's process to know
/// which app is asking, and that it is sandboxed.
#[must_use]
pub fn bus_proxy(
    runtime_dir: &Path,
    bus_dir: Option<&Path>,
    app_info: &str,
    program: Vec<String>,
) -> Plan {
    let mut plan = Plan {
        // A PID namespace of its own too: Hakoniwa mounts a /proc in
        // every container, which a shared one refuses.
        unshare: vec![Unshare::Pid, Unshare::Ipc, Unshare::Uts],
        deny_syscalls: syscall_denylist(),
        no_inherited_fds: true,
        program,
        ..Plan::default()
    };
    for path in ["/nix/store", "/etc"] {
        plan.ops.push(Op::Bind {
            src: path.into(),
            dest: path.into(),
            ro: true,
            dev: false,
            optional: true,
        });
    }
    plan.ops.push(Op::Dev("/dev".into()));
    for dir in std::iter::once(runtime_dir).chain(bus_dir.filter(|d| !d.starts_with(runtime_dir))) {
        plan.ops.push(Op::Bind {
            src: s(dir),
            dest: s(dir),
            ro: false,
            dev: false,
            optional: false,
        });
    }
    plan.ops.push(Op::File {
        dest: "/.flatpak-info".into(),
        contents: app_info.to_owned(),
    });
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bus_proxy_says_which_app_it_is() {
        let plan = bus_proxy(
            Path::new("/run/user/1000"),
            Some(Path::new("/run/user/1000")),
            "[Application]\nname=org.losos.Danube\n",
            vec!["/nix/store/x/bin/xdg-dbus-proxy".into()],
        );
        assert!(plan.ops.contains(&Op::File {
            dest: "/.flatpak-info".into(),
            contents: "[Application]\nname=org.losos.Danube\n".into(),
        }));
        // The runtime directory once, writable: the proxy makes its socket
        // there.
        let runtime: Vec<_> = plan
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Bind { dest, ro: false, .. } if dest == "/run/user/1000"))
            .collect();
        assert_eq!(runtime.len(), 1);
        // The home is not there at all, nor the launcher's descriptors,
        // its connection to the whole session bus among them.
        assert!(!plan
            .ops
            .iter()
            .any(|op| matches!(op, Op::Bind { src, .. } if src.starts_with("/home"))));
        assert!(plan.no_inherited_fds);
        // A PID namespace, without which Hakoniwa cannot mount /proc.
        assert!(plan.unshare.contains(&Unshare::Pid));
    }
}
