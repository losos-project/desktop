//! Who is at the other end of a socket: their uid, gid and groups.

use std::io;
use std::os::unix::net::UnixStream;

use miette::{IntoDiagnostic, Result, WrapErr};

/// The uid and gid of the process at the other end of `stream`.
pub(super) fn peer_credentials(stream: &UnixStream) -> Result<(u32, u32)> {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = libc::socklen_t::try_from(size_of::<libc::ucred>()).into_diagnostic()?;
    // SAFETY: cred and len are valid for writes of the sizes given.
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &raw mut len,
        )
    };
    if rc != 0 {
        return Err(io::Error::last_os_error())
            .into_diagnostic()
            .wrap_err("cannot ask who connected");
    }
    Ok((cred.uid, cred.gid))
}

/// The names of every group `uid` is in, through NSS, so systemd-homed's
/// people are found as well as /etc/group's. Empty where the user is
/// unknown, which allows nothing but an active session.
pub(super) fn group_names(uid: u32, gid: u32) -> Vec<String> {
    use std::ffi::CStr;
    let mut buf = vec![0 as libc::c_char; 16 * 1024];
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found: *mut libc::passwd = std::ptr::null_mut();
    // SAFETY: every pointer is to a live local of the size given.
    let rc = unsafe {
        libc::getpwuid_r(
            uid,
            &raw mut pwd,
            buf.as_mut_ptr(),
            buf.len(),
            &raw mut found,
        )
    };
    if rc != 0 || found.is_null() {
        return Vec::new();
    }
    let mut count: libc::c_int = 256;
    let mut gids: Vec<libc::gid_t> = vec![0; 256];
    // SAFETY: pw_name is NUL-ended inside buf; gids holds count entries.
    let rc = unsafe { libc::getgrouplist(pwd.pw_name, gid, gids.as_mut_ptr(), &raw mut count) };
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    if rc < 0 {
        return Vec::new();
    }
    gids.truncate(count);
    gids.into_iter()
        .filter_map(|gid| {
            let mut buf = vec![0 as libc::c_char; 16 * 1024];
            let mut grp: libc::group = unsafe { std::mem::zeroed() };
            let mut found: *mut libc::group = std::ptr::null_mut();
            // SAFETY: as above.
            let rc = unsafe {
                libc::getgrgid_r(
                    gid,
                    &raw mut grp,
                    buf.as_mut_ptr(),
                    buf.len(),
                    &raw mut found,
                )
            };
            (rc == 0 && !found.is_null()).then(|| {
                // SAFETY: gr_name is NUL-ended inside buf, alive here.
                unsafe { CStr::from_ptr(grp.gr_name) }
                    .to_string_lossy()
                    .into_owned()
            })
        })
        .collect()
}
