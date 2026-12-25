//! A person's account on the host.

use std::ffi::CString;

use nix::unistd::{getgrouplist, Gid, User};

/// A person on the host: who the relay reads and writes files as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub home: std::path::PathBuf,
    pub gecos: String,
}

impl Person {
    /// The account called `name`, through NSS.
    #[must_use]
    pub fn named(name: &str) -> Option<Person> {
        let account = User::from_name(name).ok().flatten()?;
        Some(Person {
            name: account.name,
            uid: account.uid.as_raw(),
            gid: account.gid.as_raw(),
            home: account.dir,
            gecos: account.gecos.to_string_lossy().into_owned(),
        })
    }

    /// Every group the person is in, for running something as them.
    #[must_use]
    pub fn groups(&self) -> Vec<u32> {
        CString::new(self.name.as_str())
            .ok()
            .and_then(|name| getgrouplist(&name, Gid::from_raw(self.gid)).ok())
            .map_or_else(
                || vec![self.gid],
                |groups| groups.into_iter().map(Gid::as_raw).collect(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_found_by_a_name_no_account_has() {
        assert_eq!(Person::named("no-such-person"), None);
        assert_eq!(Person::named("root\0"), None);
        assert_eq!(Person::named(""), None);
    }

    #[test]
    fn a_known_person_is_in_their_own_group() {
        if let Some(root) = Person::named("root") {
            assert_eq!((root.name.as_str(), root.uid), ("root", 0));
            assert!(root.groups().contains(&root.gid));
        }
    }
}
