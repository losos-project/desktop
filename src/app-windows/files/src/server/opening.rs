//! Opening a file.

use std::{
    fs::{self, File, OpenOptions},
    io,
    path::Path,
};

use crate::codes::How;

/// How a file is to be opened.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    bits: u32,
    /// What a new one's permissions are.
    mode: Option<u32>,
}

impl Opening {
    pub const fn new(bits: u32, mode: Option<u32>) -> Self {
        Self { bits, mode }
    }

    pub fn open(self, path: &Path) -> io::Result<File> {
        // A pipe would hold everything up until something opens its other
        // end, and reading some devices does more than read.
        if fs::metadata(path).is_ok_and(|about| !about.is_file()) {
            return Err(io::Error::other("not a file"));
        }
        let has = |how: How| how.is_in(self.bits);
        let mut options = File::options();
        // Appending is done by whoever asks, who says where each piece goes.
        options
            .read(has(How::Read))
            .write(has(How::Write) || has(How::Append))
            .truncate(has(How::Truncate));
        if has(How::Create) && has(How::New) {
            options.create_new(true);
        } else {
            options.create(has(How::Create));
        }
        self.with_mode(&mut options);
        options.open(path)
    }

    #[cfg(unix)]
    fn with_mode(self, options: &mut OpenOptions) {
        use std::os::unix::fs::OpenOptionsExt as _;
        if let Some(mode) = self.mode {
            options.mode(mode & 0o777);
        }
    }

    #[cfg(not(unix))]
    const fn with_mode(self, _: &mut OpenOptions) {
        let _ = self.mode;
    }
}
