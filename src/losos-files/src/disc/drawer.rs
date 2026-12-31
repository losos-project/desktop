//! Root's half for the image of a disc: it is in the files machine for as
//! long as its unit runs, which systemd starts for each person who asks.

use std::io::{self, IoSliceMut, Write as _};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd as _, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use losos_vm_call::user_state_active;
use miette::{bail, miette, IntoDiagnostic, Result, WrapErr};
use rustix::fs::{fcntl_getfl, fstat, FileType, OFlags};
use rustix::net::{
    recvmsg, sockopt::socket_peercred, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags,
};
use tracing::info;

use crate::FilesMachine;

/// Where one image is, by the serial that its unit gives it.
#[derive(Debug)]
pub struct Drawer {
    serial: String,
    machine: FilesMachine,
}

impl Drawer {
    /// The one of the unit that this program runs in: what clears up after
    /// it is another program, and finds the same.
    ///
    /// # Errors
    /// systemd did not start this.
    pub fn of_unit() -> Result<Self> {
        let unit = std::env::var("INVOCATION_ID").into_diagnostic()?;
        let serial: String = unit
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(20)
            .collect();
        if serial.len() < 20 {
            bail!("{unit:?} is no unit's");
        }
        Ok(Self {
            serial,
            machine: FilesMachine,
        })
    }

    /// Answers the person on standard input with the name the disc is mounted
    /// by, or why it is not, and returns when it was ejected.
    ///
    /// # Errors
    /// It could not be opened, or nobody was there to be told.
    pub fn serve(&self) -> Result<()> {
        let person = io::stdin().as_fd().try_clone_to_owned();
        let mut person = UnixStream::from(person.into_diagnostic()?);
        let opened = self.open(&person);
        let answer = opened.as_ref().map_err(ToString::to_string);
        let answer = serde_json::to_vec(&answer).into_diagnostic()?;
        person.write_all(&answer).into_diagnostic()?;
        drop(person);
        // The person waits for the end of the answer.
        rustix::net::shutdown(io::stdin(), rustix::net::Shutdown::Both).into_diagnostic()?;
        info!(name = opened?, "a disc is open");
        self.machine.watch(&self.serial, |_| true);
        Ok(())
    }

    fn open(&self, person: &UnixStream) -> Result<String> {
        let uid = socket_peercred(person).into_diagnostic()?.uid.as_raw();
        let session = Path::new("/run/systemd/users").join(uid.to_string());
        let session = std::fs::read_to_string(session).unwrap_or_default();
        if uid != 0 && !user_state_active(&session) {
            bail!("only who is at the screen can open a disc");
        }
        let file = Self::file(person)?;
        self.machine.insert(&self.serial, file.as_fd())?;
        let listed = self.machine.wait_for(&self.serial, "the disc")?;
        let name = listed.name().map(str::to_owned);
        name.ok_or_else(|| miette!("the disc cannot be read"))
    }

    /// The file that the person has open. Anything else that can be open,
    /// such as a device, is none of theirs to give.
    fn file(person: &UnixStream) -> Result<OwnedFd> {
        person
            .set_read_timeout(Some(Duration::from_secs(10)))
            .into_diagnostic()?;
        let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let (mut with, mut byte) = (RecvAncillaryBuffer::new(&mut space), [0]);
        let mut bytes = [IoSliceMut::new(&mut byte)];
        recvmsg(person, &mut bytes, &mut with, RecvFlags::CMSG_CLOEXEC)
            .into_diagnostic()
            .wrap_err("no disc was given")?;
        let mut files = with.drain().filter_map(|message| match message {
            RecvAncillaryMessage::ScmRights(files) => Some(files),
            _ => None,
        });
        let file = files.next().and_then(|mut files| files.next());
        let file = file.ok_or_else(|| miette!("no disc was given"))?;
        let mode = fstat(&file).into_diagnostic()?.st_mode;
        let access = fcntl_getfl(&file).into_diagnostic()?;
        if FileType::from_raw_mode(mode) != FileType::RegularFile
            || access.intersects(OFlags::WRONLY | OFlags::RDWR | OFlags::PATH)
        {
            bail!("that is not the image of a disc");
        }
        Ok(file)
    }

    /// Takes the disc from the machine, whatever became of the program that
    /// held it.
    pub fn empty(&self) {
        self.machine.empty(&self.serial);
        self.machine.take_out(&self.serial);
    }
}
