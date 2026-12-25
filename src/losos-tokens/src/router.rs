//! Which machine each CTAPHID report is for, so that no machine sees another's
//! conversation with a key.

use std::collections::BTreeMap;

use crate::{ctaphid, REPORT_LEN};

/// Where the host sends each report: to the key, to one machine, or
/// nowhere. A machine sees only the reports on channels it opened, and can
/// write only on those and on the broadcast channel to open one. The host's
/// own programs, such as a login, use the same keys beside the relay
/// through hidraw, and their channels are nobody's here, so a machine never
/// sees them either.
///
/// `M` names a machine's connection. The router holds no sockets, so the
/// rules are tested without any.
#[derive(Debug, Default)]
pub struct Router<M> {
    /// Channels a machine opened, by key.
    channels: BTreeMap<(u8, [u8; 4]), M>,
    /// INIT nonces a machine sent and the key has not answered, by key.
    pending: BTreeMap<(u8, [u8; 8]), M>,
}

impl<M: Clone + Ord> Router<M> {
    #[must_use]
    pub fn new() -> Self {
        Router {
            channels: BTreeMap::new(),
            pending: BTreeMap::new(),
        }
    }

    /// Whether `machine` may write `report` to `key`, which it may on a
    /// channel it opened, or with an INIT on the broadcast channel.
    pub fn from_machine(&mut self, machine: &M, key: u8, report: &[u8; REPORT_LEN]) -> bool {
        let channel = ctaphid::channel(report);
        if channel == ctaphid::BROADCAST {
            return match ctaphid::init_nonce(report) {
                Some(nonce) => {
                    self.pending.insert((key, nonce), machine.clone());
                    true
                }
                None => false,
            };
        }
        self.channels.get(&(key, channel)) == Some(machine)
    }

    /// The machine `report` from `key` goes to, if any.
    pub fn from_key(&mut self, key: u8, report: &[u8; REPORT_LEN]) -> Option<M> {
        let channel = ctaphid::channel(report);
        if channel == ctaphid::BROADCAST {
            let nonce = ctaphid::init_nonce(report)?;
            let machine = self.pending.remove(&(key, nonce))?;
            if let Some(opened) = ctaphid::init_channel(report) {
                self.channels.insert((key, opened), machine.clone());
            }
            return Some(machine);
        }
        self.channels.get(&(key, channel)).cloned()
    }

    /// Forgets `key`'s channels, when it is pulled out.
    pub fn key_gone(&mut self, key: u8) {
        self.channels.retain(|(k, _), _| *k != key);
        self.pending.retain(|(k, _), _| *k != key);
    }

    /// Forgets `machine`'s channels, when it hangs up.
    pub fn machine_gone(&mut self, machine: &M) {
        self.channels.retain(|_, m| m != machine);
        self.pending.retain(|_, m| m != machine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(channel: [u8; 4], cmd: u8, payload: &[u8]) -> [u8; REPORT_LEN] {
        let mut r = [0u8; REPORT_LEN];
        r[0..4].copy_from_slice(&channel);
        r[4] = cmd;
        r[5..7].copy_from_slice(&u16::try_from(payload.len()).unwrap().to_be_bytes());
        r[7..7 + payload.len()].copy_from_slice(payload);
        r
    }

    #[test]
    fn machines_see_only_their_own_channels() {
        let mut router = Router::new();
        let nonce_a = [1, 2, 3, 4, 5, 6, 7, 8];
        let nonce_b = [8, 7, 6, 5, 4, 3, 2, 1];
        assert!(router.from_machine(&"work", 0, &report(ctaphid::BROADCAST, 0x86, &nonce_a)));
        assert!(router.from_machine(&"play", 0, &report(ctaphid::BROADCAST, 0x86, &nonce_b)));

        let answer = |nonce: [u8; 8], channel: [u8; 4]| {
            let mut payload = nonce.to_vec();
            payload.extend_from_slice(&channel);
            payload.extend_from_slice(&[2, 5, 4, 0, 0x05]);
            report(ctaphid::BROADCAST, 0x86, &payload)
        };
        // The key answers play first; each answer goes to whoever asked.
        assert_eq!(
            router.from_key(0, &answer(nonce_b, [0, 0, 0, 2])),
            Some("play")
        );
        assert_eq!(
            router.from_key(0, &answer(nonce_a, [0, 0, 0, 1])),
            Some("work")
        );
        // An answer nobody asked for, such as one to the host's own login.
        assert_eq!(router.from_key(0, &answer([9; 8], [0, 0, 0, 3])), None);

        let msg = |channel| report(channel, 0x90, &[0x04]);
        assert_eq!(router.from_key(0, &msg([0, 0, 0, 1])), Some("work"));
        assert_eq!(router.from_key(0, &msg([0, 0, 0, 2])), Some("play"));
        assert_eq!(router.from_key(0, &msg([0, 0, 0, 3])), None);
        // The same channel number on another key is another channel.
        assert_eq!(router.from_key(1, &msg([0, 0, 0, 1])), None);

        // Nobody writes on another's channel, or anything but INIT on the
        // broadcast one.
        assert!(router.from_machine(&"work", 0, &msg([0, 0, 0, 1])));
        assert!(!router.from_machine(&"work", 0, &msg([0, 0, 0, 2])));
        assert!(!router.from_machine(&"work", 0, &msg([0, 0, 0, 3])));
        assert!(!router.from_machine(&"work", 0, &report(ctaphid::BROADCAST, 0x90, &[4])));

        router.machine_gone(&"work");
        assert_eq!(router.from_key(0, &msg([0, 0, 0, 1])), None);
        assert_eq!(router.from_key(0, &msg([0, 0, 0, 2])), Some("play"));
        router.key_gone(0);
        assert_eq!(router.from_key(0, &msg([0, 0, 0, 2])), None);
    }
}
