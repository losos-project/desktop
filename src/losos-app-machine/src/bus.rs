//! The app's part of the person's session bus.

use std::fs::File;
use std::process::{Child, Stdio};

use miette::{Context, IntoDiagnostic, Result};

use crate::instance::Instance;
use crate::names::AppId;
use crate::permissions::Permissions;
use crate::person::Person;
use crate::port::Port;
use crate::tool::{Tool, Tools};

/// `xdg-dbus-proxy` on the host, between the machine and the bus. It lets
/// through what Flatpak lets every app do, and the services the app's
/// permissions name. The portals know the app by the proxy's
/// `/.flatpak-info`, exactly as they know a Flatpak app that runs here.
pub struct Bus;

impl Bus {
    pub fn start(
        tools: &Tools,
        person: &Person,
        instance: &Instance,
        app: &AppId,
        permissions: &Permissions,
    ) -> Result<Child> {
        let address = std::env::var("DBUS_SESSION_BUS_ADDRESS")
            .unwrap_or_else(|_| format!("unix:path={}/bus", person.runtime.display()));
        let info = File::open(instance.info()).into_diagnostic()?;
        let sandbox = File::create(instance.sandbox()).into_diagnostic()?;
        tools
            .command(Tool::Bubblewrap)
            .args(["--die-with-parent", "--ro-bind", "/nix/store", "/nix/store"])
            .arg("--bind")
            .args([&person.runtime, &person.runtime])
            .args(Self::binds(&address))
            .arg("--lock-file")
            .arg(instance.lock())
            // A file rather than a mount, as Flatpak has it: a mount would
            // be gone, and the name with it, while the process still ends.
            .args(["--perms", "0600", "--file", "0", "/.flatpak-info"])
            .args(["--info-fd", "1", "--"])
            .arg(tools.path(Tool::BusProxy))
            .arg(address)
            .arg(instance.socket(Port::Bus))
            .args(Self::filter(app, permissions))
            .stdin(Stdio::from(info))
            .stdout(Stdio::from(sandbox))
            .spawn()
            .into_diagnostic()
            .wrap_err("starting the app's session bus")
    }

    /// The person's bus itself, for the proxy to reach. Theirs is in their
    /// runtime folder, but `dbus-run-session` keeps its own in `/tmp`.
    fn binds(address: &str) -> Vec<&str> {
        address
            .split(';')
            .filter_map(|bus| {
                bus.strip_prefix("unix:")?
                    .split(',')
                    .find_map(|part| part.strip_prefix("path="))
            })
            .flat_map(|path| ["--bind-try", path, path])
            .collect()
    }

    fn filter(app: &AppId, permissions: &Permissions) -> Vec<String> {
        let mut filter = vec![
            "--filter".to_owned(),
            format!("--own={app}.*"),
            format!("--own=org.mpris.MediaPlayer2.{app}.*"),
        ];
        // By name, not `org.freedesktop.portal.*`: Flatpak's own portal is
        // under that too, and runs the app's programs on the host.
        for portal in ["Desktop", "Documents", "Fcitx", "IBus"] {
            let name = format!("org.freedesktop.portal.{portal}");
            filter.push(format!("--call={name}=*"));
            filter.push(format!("--broadcast={name}=@/org/freedesktop/portal/*"));
        }
        filter.extend(permissions.owned().map(|name| format!("--own={name}")));
        filter.extend(permissions.services().map(|name| format!("--talk={name}")));
        filter
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_proxy_sees_a_bus_wherever_it_is() {
        let bus = "/tmp/dbus-M4";
        let address = format!("unix:abstract=/a;unix:path={bus},guid=09836c");
        assert_eq!(Bus::binds(&address), ["--bind-try", bus, bus]);
    }

    #[test]
    fn an_app_owns_only_its_own_names() {
        let app = AppId::parse("org.gimp.GIMP").unwrap();
        let text = "[Session Bus Policy]\norg.freedesktop.Flatpak=talk\norg.freedesktop.Notifications=talk\n";
        let filter = Bus::filter(&app, &Permissions::new(text, vec![]));
        assert_eq!(filter[0], "--filter");
        assert_eq!(filter[1], "--own=org.gimp.GIMP.*");
        assert_eq!(
            filter.last().unwrap(),
            "--talk=org.freedesktop.Notifications"
        );
        // Nor does a pattern let it reach Flatpak's portal.
        let reaches = |f: &String| f.contains("Flatpak") || f.contains("portal.*");
        assert!(!filter.iter().any(reaches));
    }
}
