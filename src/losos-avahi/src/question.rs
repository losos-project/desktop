//! What a program asks for.

use crate::error::Refusal;

/// The network cards and the addresses it asks about. Avahi writes -1 for any
/// of them, 0 for IPv4 and 1 for IPv6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    card: i32,
    protocol: i32,
}

impl Reach {
    pub const fn new(card: i32, protocol: i32) -> Self {
        Self { card, protocol }
    }

    /// The card as resolved takes it, where 0 is any.
    pub fn card(self) -> i32 {
        self.card.max(0)
    }

    /// The protocol an answer names.
    pub const fn protocol(self) -> i32 {
        if self.protocol == 1 { 1 } else { 0 }
    }

    /// The same for resolved, which has mDNS over IPv4 and IPv6 as bits.
    pub const fn flags(self) -> u64 {
        match self.protocol {
            0 => 1 << 3,
            1 => 1 << 4,
            _ => 1 << 3 | 1 << 4,
        }
    }
}

/// A kind of service on the local network, `_ipp._tcp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind(String);

impl Kind {
    /// Of a kind and a domain, for which nothing stands for `local`.
    pub fn new(kind: &str, domain: &str) -> Result<Self, Refusal> {
        if !matches!(domain.trim_end_matches('.'), "" | "local") {
            return Err(Refusal::Domain);
        }
        let name = kind
            .strip_suffix("._tcp")
            .or_else(|| kind.strip_suffix("._udp"))
            .and_then(|kind| kind.strip_prefix('_'));
        let is_plain = |name: &str| {
            let mut bytes = name.bytes();
            !name.is_empty() && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        };
        if name.is_some_and(is_plain) {
            Ok(Self(kind.to_owned()))
        } else {
            Err(Refusal::Type)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name everybody with such a service answers to.
    pub fn name(&self) -> String {
        format!("{}.local", self.0)
    }
}
