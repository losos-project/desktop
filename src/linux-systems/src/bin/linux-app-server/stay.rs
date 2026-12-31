//! Apps whose first program starts the real one and ends, as code editors'
//! and browsers' do. waypipe takes an app for over when its program is.

use std::{ffi::OsString, io, process::Command};

use rustix::{
    io::Errno,
    process::{WaitOptions, getpid, set_child_subreaper, wait},
};

/// Waits for an app and everything it started.
pub struct Stay;

impl Stay {
    pub fn with(app: &[OsString]) -> io::Result<()> {
        // What is left behind becomes this program's child, not systemd's.
        set_child_subreaper(Some(getpid()))?;
        let Some((program, arguments)) = app.split_first() else {
            return Ok(());
        };
        // It is waited for below, with the others.
        let _app = Command::new(program).args(arguments).spawn()?;
        loop {
            match wait(WaitOptions::empty()) {
                Ok(_) | Err(Errno::INTR) => {}
                Err(_) => return Ok(()),
            }
        }
    }
}
