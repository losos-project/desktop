//! What the sandbox shows of the session's runtime directory.

use super::{s, Session};
use crate::{Op, Plan};

/// An empty runtime directory with only the sockets it needs.
pub(super) fn bind_sockets(plan: &mut Plan, session: &Session) {
    let run = &session.runtime_dir;
    plan.ops.push(Op::Tmpfs(s(run)));
    for name in [
        session.wayland_display.as_str(),
        "pipewire-0",
        "pulse/native",
        // derisk's agent socket and theme: menus in the palette, the theme.
        "derisk",
        // The accessibility bus, which WebKit hands on to each page's sandbox.
        "at-spi",
        // WebKit puts its own sockets for the web processes' D-Bus proxy
        // here; the runtime tmpfs already allows that.
    ] {
        let path = run.join(name);
        plan.ops.push(Op::Bind {
            src: s(&path),
            dest: s(&path),
            ro: false,
            dev: false,
            optional: true,
        });
    }
    if let Some(proxy) = &session.bus_proxy {
        plan.ops.push(Op::Bind {
            src: s(proxy),
            dest: s(&run.join("bus")),
            ro: false,
            dev: false,
            optional: false,
        });
        plan.env.push((
            "DBUS_SESSION_BUS_ADDRESS".into(),
            Some(format!("unix:path={}", s(&run.join("bus")))),
        ));
    } else {
        plan.env.push(("DBUS_SESSION_BUS_ADDRESS".into(), None));
    }
    if let Some(documents) = &session.documents {
        plan.ops.push(Op::Bind {
            src: s(documents),
            dest: s(&run.join("doc")),
            ro: false,
            dev: false,
            optional: true,
        });
    }
}
