//! Whose machine is whose, and where on the host each person's session is
//! reached.

use std::path::PathBuf;

/// A person's machine is at vsock address `CID_BASE + uid`. Unique for
/// every account, fixed, so neither end has to ask, and far above
/// the addresses people's machines get from 3 and the service machines' 41xx.
pub const CID_BASE: u32 = 1_000_000;

/// Someone who may have a machine of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    pub uid: u32,
}

impl Person {
    /// The person with `uid`. Accounts that run nothing, root and the
    /// system's, are nobody here.
    #[must_use]
    pub fn new(uid: u32) -> Option<Self> {
        CID_BASE.checked_add(uid)?;
        (uid >= 1000).then_some(Self { uid })
    }

    /// Whose machine is at vsock address `cid`. The host, the service
    /// machines and the ones numbered from 3 are nobody's.
    #[must_use]
    pub fn with_machine(cid: u32) -> Option<Self> {
        Self::new(cid.checked_sub(CID_BASE)?)
    }

    /// The vsock address of their machine.
    #[must_use]
    pub fn cid(self) -> u32 {
        CID_BASE + self.uid
    }

    /// Their machine's unit, which `serve-open` starts.
    #[must_use]
    pub fn unit(self) -> String {
        format!("losos-agent-machine@{}.service", self.uid)
    }

    /// Their runtime folder, which logind makes theirs alone while they
    /// are signed in.
    #[must_use]
    pub fn runtime(self) -> PathBuf {
        PathBuf::from(format!("/run/user/{}", self.uid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_person_has_an_address_of_their_own() {
        for (uid, cid) in [(1000, 1_001_000), (60001, 1_060_001)] {
            let person = Person::new(uid).unwrap();
            assert_eq!(person.cid(), cid);
            assert_eq!(Person::with_machine(cid), Some(person));
        }
        for uid in [0, 999, u32::MAX] {
            assert_eq!(Person::new(uid), None);
        }
    }

    #[test]
    fn no_other_address_is_anyones() {
        // The hypervisor, this computer, the host, one of a person's machine, a
        // service machine, and where root's and a system account's would be.
        for cid in [0, 1, 2, 3, 4104, CID_BASE - 1, CID_BASE, CID_BASE + 999] {
            assert_eq!(Person::with_machine(cid), None, "{cid}");
        }
    }

    #[test]
    fn a_person_is_reached_in_their_own_folder() {
        let person = Person { uid: 60001 };
        assert_eq!(person.runtime(), PathBuf::from("/run/user/60001"));
        assert_eq!(person.unit(), "losos-agent-machine@60001.service");
    }
}
