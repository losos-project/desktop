//! The person's half: asks for a drive, and waits for its folder.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::SystemTime;

use miette::{miette, IntoDiagnostic, Result, WrapErr};

use crate::{Drive, FilesMachine, Folder, Listed, Password, Record, State};

/// A drive someone asked for.
#[derive(Debug)]
pub enum Opening {
    /// One of the PC's own.
    Own(Drive, Record),
    /// An encrypted stick, which the machine has already.
    Stick(Listed),
}

impl Opening {
    /// Every drive that could be asked for: those that are not open yet.
    ///
    /// # Errors
    /// `lsblk` does not say what there is.
    pub fn offered() -> Result<Vec<Drive>> {
        let all = Drive::all()?;
        let state = |drive: &Drive| Record::of(drive.device()).ok()?.read();
        let own: Vec<State> = all.iter().filter_map(state).collect();
        let is_own = |stick: &Listed| own.iter().any(|one| one.plug().serial() == stick.serial());
        let listed = FilesMachine.listed().unwrap_or_default();
        let sticks = listed.iter().filter(|one| one.is_locked() && !is_own(one));
        let sticks: Vec<Drive> = sticks.map(Listed::drive).collect();
        let closed = |drive: &Drive| Record::of(drive.device()).is_ok_and(|r| !r.is_open(&listed));
        Ok(all.into_iter().filter(closed).chain(sticks).collect())
    }

    fn locked() -> impl Iterator<Item = Listed> {
        let listed = FilesMachine.listed().unwrap_or_default();
        listed.into_iter().filter(Listed::is_locked)
    }

    /// The drive on `device`, as it is offered.
    ///
    /// # Errors
    /// It is no drive that can be opened.
    pub fn of(device: &str) -> Result<Self> {
        if device.starts_with("stick-") {
            return Self::locked()
                .find(|stick| stick.drive().device() == device)
                .map(Self::Stick)
                .ok_or_else(|| miette!("{device} is no drive that can be opened"));
        }
        Ok(Self::Own(Drive::on(device)?, Record::of(device)?))
    }

    /// Opens it, with its password if it is encrypted, and gives the folder
    /// the person finds it at.
    ///
    /// # Errors
    /// Nobody allowed it, the password is wrong, or it could not be opened.
    pub fn open(&self) -> Result<PathBuf> {
        let name = match self {
            Self::Stick(stick) => Self::unlock(stick, &stick.drive())?,
            Self::Own(drive, record) => match Self::handed_over(drive, record)? {
                State::Open(_, name) => name,
                State::Opening(plug) | State::Locked(plug) => {
                    let listed = FilesMachine.find(plug.serial()).flatten();
                    let listed = listed.ok_or_else(|| miette!("{} is gone", drive.name()))?;
                    Self::unlock(&listed, drive)?
                }
            },
        };
        Folder::of(&name)?.wait()
    }

    fn unlock(listed: &Listed, drive: &Drive) -> Result<String> {
        FilesMachine.unlock(listed.device(), &Password::of(&drive.name())?)
    }

    /// Has the drive's unit started, for which polkit asks an administrator's
    /// password, unless the machine has it and only its password was wrong.
    fn handed_over(drive: &Drive, record: &Record) -> Result<State> {
        if let Some(state @ State::Locked(_)) = record.read() {
            return Ok(state);
        }
        let unit = format!("losos-files-drive@{}.service", drive.device());
        let now = SystemTime::now();
        let asked = Command::new("losos-system")
            .args(["start", &unit])
            .stderr(Stdio::piped())
            .output()
            .into_diagnostic()
            .wrap_err("cannot run losos-system")?;
        if let Some(state @ (State::Open(..) | State::Locked(_))) = record.read() {
            return Ok(state);
        }
        let refused = || String::from_utf8_lossy(&asked.stderr).trim().to_owned();
        let why = record.failure(now).unwrap_or_else(refused);
        Err(miette!("{why}"))
    }
}
