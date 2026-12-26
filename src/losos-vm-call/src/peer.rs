//! Who is at the other end of a socket: their uid, gid and groups.

use std::ffi::CString;
use std::io;
use std::os::unix::net::UnixStream;

use miette::{IntoDiagnostic, Result, WrapErr};
use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
use nix::unistd::{getgrouplist, Gid, Group, Uid, User};

/// The uid and gid of the process at the other end of `stream`.
pub(super) fn peer_credentials(stream: &UnixStream) -> Result<(u32, u32)> {
    let peer = getsockopt(stream, PeerCredentials)
        .map_err(io::Error::from)
        .into_diagnostic()
        .wrap_err("cannot ask who connected")?;
    Ok((peer.uid(), peer.gid()))
}

/// The names of every group `uid` is in, through NSS, so systemd-homed's
/// people are found as well as /etc/group's. Empty where the user is
/// unknown, which allows nothing but an active session.
pub(super) fn group_names(uid: u32, gid: u32) -> Vec<String> {
    let Ok(Some(user)) = User::from_uid(Uid::from_raw(uid)) else {
        return Vec::new();
    };
    let Ok(name) = CString::new(user.name) else {
        return Vec::new();
    };
    let Ok(groups) = getgrouplist(&name, Gid::from_raw(gid)) else {
        return Vec::new();
    };
    // A group that cannot be looked up has no name to allow anyone by.
    groups
        .into_iter()
        .filter_map(|gid| Group::from_gid(gid).ok().flatten())
        .map(|group| group.name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernel_says_who_connected() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        assert_eq!(
            peer_credentials(&ours).unwrap(),
            (Uid::effective().as_raw(), Gid::effective().as_raw())
        );
    }

    #[test]
    fn someone_known_has_the_group_they_came_with() {
        if let Ok(Some(root)) = User::from_uid(Uid::from_raw(0)) {
            let group = Group::from_gid(root.gid).unwrap().unwrap();
            assert!(group_names(0, root.gid.as_raw()).contains(&group.name));
        }
    }

    #[test]
    fn someone_unknown_has_no_groups() {
        // Not even the one they came with, which here is root's.
        let nobody = 3_999_999_999;
        assert_eq!(User::from_uid(Uid::from_raw(nobody)).unwrap(), None);
        assert_eq!(group_names(nobody, 0), Vec::<String>::new());
    }
}
