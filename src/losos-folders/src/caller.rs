//! The program behind a request of the kernel's.

use std::ffi::OsStr;
use std::path::PathBuf;

use losos_asking::AppId;
use losos_asking::KeyFile;

/// The thread that waits for an answer.
#[derive(Clone, Copy, Debug)]
pub struct Caller(pub u32);

impl Caller {
    /// Which running copy of `app` this is, or `None` if it is not that app.
    /// Flatpak puts `/.flatpak-info` at the root of what an app sees, and the
    /// app cannot change it.
    pub fn instance_of(self, app: &AppId) -> Option<String> {
        let info = KeyFile::read(&self.proc("root/.flatpak-info"));
        let name = AppId::new(OsStr::new(info.get("Application", "name")?))?;
        let instance = info.get("Instance", "instance-id")?;
        (&name == app).then(|| instance.to_owned())
    }

    /// Whether it is gone, or has been killed and only waits for its answer:
    /// the kernel lets it end no sooner.
    pub fn is_leaving(self) -> bool {
        let Ok(status) = std::fs::read_to_string(self.proc("status")) else {
            return true;
        };
        // Signal 9 is bit 8. Any signal that ends a program becomes that one.
        status
            .lines()
            .filter_map(|line| {
                line.strip_prefix("SigPnd:")
                    .or(line.strip_prefix("ShdPnd:"))
            })
            .filter_map(|set| u64::from_str_radix(set.trim(), 16).ok())
            .any(|set| set & 0x100 != 0)
    }

    fn proc(self, file: &str) -> PathBuf {
        PathBuf::from(format!("/proc/{}/{file}", self.0))
    }
}
