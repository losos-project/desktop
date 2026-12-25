//! A person's account on the host.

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
    pub fn named(name: &str) -> Option<Person> {
        let name = std::ffi::CString::new(name).ok()?;
        let mut buf = vec![0 as libc::c_char; 16 * 1024];
        // SAFETY: passwd is plain data; zero is valid for every field.
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: every pointer is to a live local of the size given.
        let rc = unsafe {
            libc::getpwnam_r(
                name.as_ptr(),
                &mut pwd,
                buf.as_mut_ptr(),
                buf.len(),
                &mut found,
            )
        };
        if rc != 0 || found.is_null() {
            return None;
        }
        let text = |p: *const libc::c_char| {
            if p.is_null() {
                String::new()
            } else {
                // SAFETY: NUL-ended inside buf, alive here.
                unsafe { std::ffi::CStr::from_ptr(p) }
                    .to_string_lossy()
                    .into_owned()
            }
        };
        Some(Person {
            name: text(pwd.pw_name),
            uid: pwd.pw_uid,
            gid: pwd.pw_gid,
            home: text(pwd.pw_dir).into(),
            gecos: text(pwd.pw_gecos),
        })
    }

    /// Every group the person is in, for running something as them.
    pub fn groups(&self) -> Vec<libc::gid_t> {
        let Ok(name) = std::ffi::CString::new(self.name.as_str()) else {
            return vec![self.gid];
        };
        let mut count: libc::c_int = 256;
        let mut gids = vec![0 as libc::gid_t; count as usize];
        // SAFETY: name is NUL-ended; gids holds count entries.
        let rc =
            unsafe { libc::getgrouplist(name.as_ptr(), self.gid, gids.as_mut_ptr(), &mut count) };
        if rc < 0 {
            return vec![self.gid];
        }
        gids.truncate(count as usize);
        gids
    }
}
