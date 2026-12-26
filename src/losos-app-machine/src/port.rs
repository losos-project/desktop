//! The vsock ports a machine reaches the host's sockets at.

/// One of the host's sockets, as the machine's vsock port for it. libkrun
/// connects each port to one Unix socket, so nothing else is reachable.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Port {
    /// The app's windows: waypipe, at the port it has in every guest.
    Windows = 7350,
    /// The app's part of the person's session bus.
    Bus = 7351,
    /// The sound server for apps' machines, which is not the person's own.
    Sound = 7352,
    /// The app's secret, from the host's secret portal.
    Secret = 7353,
    /// When the app may start: once the connection ends.
    Start = 7354,
}

impl Port {
    /// Its number.
    #[must_use]
    pub const fn number(self) -> u32 {
        self as u32
    }

    /// Several, as the guest is told them.
    #[must_use]
    pub fn list(ports: &[Self]) -> String {
        let names: Vec<_> = ports.iter().map(|port| port.socket()).collect();
        names.join(",")
    }

    /// The other way round; a name that is none of theirs is left out.
    #[must_use]
    pub fn listed(names: &str) -> Vec<Self> {
        let all = [
            Self::Windows,
            Self::Bus,
            Self::Sound,
            Self::Secret,
            Self::Start,
        ];
        all.into_iter()
            .filter(|port| names.split(',').any(|name| name == port.socket()))
            .collect()
    }

    /// The name of its socket, in the machine's folder on the host.
    #[must_use]
    pub const fn socket(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Bus => "bus",
            Self::Sound => "sound",
            Self::Secret => "secret",
            Self::Start => "start",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_reads_back() {
        let ports = [Port::Windows, Port::Sound];
        assert_eq!(Port::listed(&Port::list(&ports)), ports);
        assert_eq!(Port::listed(""), []);
    }
}
