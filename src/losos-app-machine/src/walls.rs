//! What libkrun itself may do on the host.

use std::path::Path;

use crate::tool::Tools;

/// Guest-visible DNS. pasta advertises this and forwards queries to
/// resolved on the host, which `map-host-loopback=none` otherwise hides.
const GUEST_DNS: &str = "10.0.2.3";
const HOST_DNS: &str = "127.0.0.53";

/// How `pasta` keeps an app from the programs on this computer, and still
/// has it find the names of servers.
#[derive(Clone, Copy, Debug)]
pub struct Resolver;

impl Resolver {
    pub const fn address() -> &'static str {
        GUEST_DNS
    }

    pub const fn options() -> [&'static str; 10] {
        [
            "--map-guest-addr",
            "none",
            "--map-host-loopback",
            "none",
            "--dns",
            GUEST_DNS,
            "--dns-forward",
            GUEST_DNS,
            "--dns-host",
            HOST_DNS,
        ]
    }
}

/// What the container has and the machine must not. libkrun shares all of
/// the container with its machine, which is trusted no more than the app.
#[derive(Clone, Copy)]
enum Hidden {
    /// The computer's devices.
    Devices,
    /// Its services and programs, which Podman puts in every `/sys`.
    Groups,
    /// libkrun's memory, as files: writing to one is running on the host.
    Memory,
    /// The same, by its threads.
    Threads,
}

impl Hidden {
    const fn path(self) -> &'static str {
        match self {
            Self::Devices => "/sys",
            Self::Groups => "/sys/fs",
            Self::Memory => "/proc/1/mem",
            Self::Threads => "/proc/1/task",
        }
    }

    /// With a graphics card, the machine has a `/sys` of that card alone,
    /// which hides the computer's (`Card::describe`).
    fn list(card: bool) -> String {
        let hidden: &[Self] = if card {
            &[Self::Groups, Self::Memory, Self::Threads]
        } else {
            &[Self::Devices, Self::Memory, Self::Threads]
        };
        let paths: Vec<_> = hidden.iter().map(|hidden| hidden.path()).collect();
        paths.join(":")
    }
}

/// The container around a machine. libkrun and passt are its programs, and
/// an app that breaks out of its machine is one of them. They run as the
/// person, and have the folders and sockets the machine has and no more.
#[derive(Clone, Copy, Debug)]
pub struct Walls<'a> {
    pub tools: &'a Tools,
    /// Whether the app may use the network.
    pub network: bool,
    /// Whether it has the graphics card.
    pub card: bool,
    /// Where pasta leaves its process number, for one that holds it.
    pub hold: Option<&'a Path>,
}

impl Walls<'_> {
    /// The options of `podman run` that make them.
    pub fn options(self) -> Vec<String> {
        let calls = self.tools.system_calls();
        let mut options = vec![
            "--cap-drop=all".into(),
            "--security-opt=no-new-privileges".into(),
            "--security-opt=label=disable".into(),
            format!("--security-opt=mask={}", Hidden::list(self.card)),
            format!("--security-opt=seccomp={}", calls.display()),
        ];
        // Through a network card, so that an app Flatpak keeps offline is:
        // libkrun's own way hands every program in the machine the network.
        // pasta gives containers an address for what listens on the host for
        // its own programs. An app has no business there. DNS is 10.0.2.3,
        // forwarded to resolved; 127.0.0.53 is on loopback and would be hidden.
        options.extend(if self.network {
            vec![
                pasta_network(self.hold),
                format!("--dns={GUEST_DNS}"),
                "--annotation=krun.use_passt=1".into(),
            ]
        } else {
            vec!["--network=none".into()]
        });
        options
    }
}

fn pasta_network(hold: Option<&Path>) -> String {
    let hold = hold.map(|file| format!(",--pid,{}", file.display()));
    let hold = hold.unwrap_or_default();
    format!("--network=pasta:{}{hold}", Resolver::options().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_app_with_the_permission_has_a_network_card() {
        let tools = &Tools::at("/nix/store/tools/bin");
        let options = |network| {
            let hold = None;
            Walls {
                tools,
                network,
                card: false,
                hold,
            }
            .options()
        };
        assert!(options(false).contains(&"--network=none".into()));
        assert!(options(true).contains(&"--annotation=krun.use_passt=1".into()));
        let calls = "/nix/store/tools/share/losos-app-machine/system-calls.json";
        for network in [false, true] {
            assert!(options(network).contains(&format!("--security-opt=seccomp={calls}")));
        }
    }

    #[test]
    fn a_network_card_names_resolved_as_dns_and_hides_this_pcs_loopback() {
        let tools = &Tools::at("/nix/store/tools/bin");
        let options = Walls {
            tools,
            network: true,
            card: false,
            hold: None,
        }
        .options();
        let pasta = options
            .iter()
            .find(|option| option.starts_with("--network=pasta:"))
            .expect("pasta");
        assert!(pasta.contains("--map-host-loopback,none"), "{pasta}");
        assert!(pasta.contains("--dns,10.0.2.3"), "{pasta}");
        assert!(pasta.contains("--dns-forward,10.0.2.3"), "{pasta}");
        assert!(pasta.contains("--dns-host,127.0.0.53"), "{pasta}");
        assert!(options.contains(&"--dns=10.0.2.3".into()));
    }

    #[test]
    fn a_machine_never_sees_the_computers_devices_or_services() {
        assert_eq!(Hidden::list(false), "/sys:/proc/1/mem:/proc/1/task");
        assert_eq!(Hidden::list(true), "/sys/fs:/proc/1/mem:/proc/1/task");
    }
}
