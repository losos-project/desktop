//! A file's size, times and permissions, as SFTP writes them.

use std::{
    fs::{File, FileTimes, Metadata},
    io,
    path::Path,
    time::{Duration, SystemTime},
};

use crate::{packet::Packet, reply::Reply, status::Status};

#[cfg_attr(windows, path = "attributes/windows.rs")]
#[cfg_attr(not(windows), path = "attributes/unix.rs")]
mod system;

/// What systems do differently with them.
trait Files {
    fn owner(file: &Metadata) -> Option<(u32, u32)>;
    fn set_owner(path: &Path, owner: (u32, u32)) -> io::Result<()>;
    fn mode(file: &Metadata) -> u32;
    fn set_mode(path: &Path, mode: u32) -> io::Result<()>;
    /// The file, opened to set its times.
    fn for_times(path: &Path) -> io::Result<File>;
}

/// Which of them a packet has, as bits.
#[derive(Clone, Copy, Debug)]
#[repr(u32)]
enum Has {
    Size = 1,
    Owner = 2,
    Mode = 4,
    Times = 8,
    More = 0x8000_0000,
}

/// The ones a request changes, or an answer tells.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Attributes {
    size: Option<u64>,
    owner: Option<(u32, u32)>,
    mode: Option<u32>,
    /// When it was read and changed last.
    times: Option<(u32, u32)>,
}

impl Attributes {
    pub fn read(packet: &mut Packet) -> Result<Self, Status> {
        let bits = packet.number()?;
        let has = |what: Has| bits & what as u32 != 0;
        let mut own = Self::default();
        if has(Has::Size) {
            own.size = Some(packet.long()?);
        }
        if has(Has::Owner) {
            own.owner = Some((packet.number()?, packet.number()?));
        }
        if has(Has::Mode) {
            own.mode = Some(packet.number()?);
        }
        if has(Has::Times) {
            own.times = Some((packet.number()?, packet.number()?));
        }
        if has(Has::More) {
            for _ in 0..packet.number()? {
                packet.text()?;
                packet.text()?;
            }
        }
        Ok(own)
    }

    pub fn of(file: &Metadata) -> Self {
        let seconds = |time: Option<SystemTime>| {
            let since = time?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
            Some(u32::try_from(since.as_secs()).unwrap_or(u32::MAX))
        };
        let changed = seconds(file.modified().ok()).unwrap_or(0);
        Self {
            size: Some(file.len()),
            owner: system::Here::owner(file),
            mode: Some(system::Here::mode(file)),
            times: Some((seconds(file.accessed().ok()).unwrap_or(changed), changed)),
        }
    }

    /// A folder that is in no filesystem, only here.
    pub fn of_top() -> Self {
        Self {
            size: Some(0),
            mode: Some(0o40555),
            ..Self::default()
        }
    }

    pub const fn mode(&self) -> Option<u32> {
        self.mode
    }

    pub fn write(&self, to: Reply) -> Reply {
        let bit = |there: bool, what: Has| if there { what as u32 } else { 0 };
        let mut to = to.number(
            bit(self.size.is_some(), Has::Size)
                | bit(self.owner.is_some(), Has::Owner)
                | bit(self.mode.is_some(), Has::Mode)
                | bit(self.times.is_some(), Has::Times),
        );
        if let Some(size) = self.size {
            to = to.long(size);
        }
        if let Some((user, group)) = self.owner {
            to = to.number(user).number(group);
        }
        if let Some(mode) = self.mode {
            to = to.number(mode);
        }
        if let Some((read, changed)) = self.times {
            to = to.number(read).number(changed);
        }
        to
    }

    /// Gives the file at `path` these.
    pub fn apply(&self, path: &Path) -> Result<(), Status> {
        if let Some(size) = self.size {
            File::options().write(true).open(path)?.set_len(size)?;
        }
        if let Some(owner) = self.owner {
            system::Here::set_owner(path, owner)?;
        }
        if let Some(mode) = self.mode {
            system::Here::set_mode(path, mode)?;
        }
        if let Some(times) = self.times {
            system::Here::for_times(path)?.set_times(Self::file_times(times))?;
        }
        Ok(())
    }

    /// Gives an open file these. Its path is for what only a path can do.
    pub fn apply_open(&self, file: &File, path: &Path) -> Result<(), Status> {
        if let Some(size) = self.size {
            file.set_len(size)?;
        }
        if let Some(times) = self.times {
            file.set_times(Self::file_times(times))?;
        }
        let rest = Self {
            size: None,
            times: None,
            ..self.clone()
        };
        rest.apply(path)
    }

    fn file_times((read, changed): (u32, u32)) -> FileTimes {
        let time = |seconds: u32| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds.into());
        let times = FileTimes::new();
        times.set_accessed(time(read)).set_modified(time(changed))
    }
}
