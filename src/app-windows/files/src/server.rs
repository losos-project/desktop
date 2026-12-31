//! The server: what each request does.

use std::{
    fs,
    io::{self, BufReader, BufWriter, Read, Write},
};

use crate::{
    attributes::Attributes,
    codes::{Answer, Request},
    folder::Folder,
    handles::{Handle, Handles, OpenFile},
    packet::Packet,
    place::Place,
    reply::Reply,
    status::Status,
};

mod change;
mod opening;

/// Serves this system's files, as the user it runs as may use them.
#[derive(Debug, Default)]
pub struct Server {
    handles: Handles,
}

impl Server {
    /// Answers `from` in `to` until the other end hangs up.
    ///
    /// # Errors
    /// If the connection breaks, or what comes is no SFTP.
    pub fn serve(from: impl Read, to: impl Write) -> io::Result<()> {
        let mut from = BufReader::with_capacity(256 << 10, from);
        let mut to = BufWriter::with_capacity(256 << 10, to);
        let mut own = Self::default();
        while let Some(packet) = Packet::next(&mut from)? {
            own.answer(&packet)
                .map_err(|_| io::Error::other("the other end speaks no SFTP"))?
                .send(&mut to)?;
            // Several requests that came together are answered together.
            if from.buffer().is_empty() {
                to.flush()?;
            }
        }
        to.flush()
    }

    /// The error is for a packet that has not even a number.
    fn answer(&mut self, packet: &[u8]) -> Result<Reply, Status> {
        let mut packet = Packet::new(packet);
        let request = Request::of(packet.byte()?);
        if request == Some(Request::Init) {
            return Ok(Self::hello());
        }
        let id = packet.number()?;
        let answer = request.map_or(Err(Status::Unsupported), |request| {
            self.obey(request, id, &mut packet)
        });
        Ok(answer.unwrap_or_else(|status| status.reply(id)))
    }

    /// Version 3, and what this can do beyond it.
    fn hello() -> Reply {
        let more = [
            "posix-rename@openssh.com",
            "hardlink@openssh.com",
            "fsync@openssh.com",
        ];
        let hello = Reply::of(Answer::Version as u8).number(3);
        more.into_iter()
            .fold(hello, |hello, name| hello.text(name.as_bytes()).text(b"1"))
    }

    fn obey(&mut self, request: Request, id: u32, packet: &mut Packet) -> Result<Reply, Status> {
        match request {
            Request::Open => self.open(id, packet),
            Request::Read => {
                let file = self.handles.file(packet.text()?)?;
                let data = file.read(packet.long()?, packet.number()?)?;
                Ok(Reply::answer(Answer::Data, id).text(&data))
            }
            Request::HandleStat => {
                let file = self.handles.file(packet.text()?)?;
                Ok(Self::told(id, &Attributes::of(&file.file().metadata()?)))
            }
            Request::LinkStat | Request::Stat => {
                let place = Place::of(packet.text()?)?;
                let about = match request {
                    _ if place.is_top() => Attributes::of_top(),
                    Request::Stat => Attributes::of(&fs::metadata(place.path()?)?),
                    _ => Attributes::of(&fs::symlink_metadata(place.path()?)?),
                };
                Ok(Self::told(id, &about))
            }
            Request::OpenFolder => {
                let folder = Folder::open(&Place::of(packet.text()?)?)?;
                let name = self.handles.keep(Handle::Folder(folder))?;
                Ok(Reply::answer(Answer::Handle, id).text(&name))
            }
            Request::ReadFolder => Ok(self.handles.folder(packet.text()?)?.read(id)),
            Request::RealPath => {
                let path = Place::of(packet.text()?)?.text();
                Ok(Folder::names(id, &[(path, Attributes::default())]))
            }
            Request::ReadLink => {
                let place = Place::of(packet.text()?)?;
                let target = Place::link_text(&fs::read_link(place.path()?)?);
                Ok(Folder::names(id, &[(target, Attributes::default())]))
            }
            _ => {
                self.change(request, packet)?;
                Ok(Status::Done.reply(id))
            }
        }
    }

    fn told(id: u32, about: &Attributes) -> Reply {
        about.write(Reply::answer(Answer::Attributes, id))
    }

    fn open(&mut self, id: u32, packet: &mut Packet) -> Result<Reply, Status> {
        let place = Place::of(packet.text()?)?;
        let path = place.path()?;
        let bits = packet.number()?;
        let mode = Attributes::read(packet)?.mode();
        let file = opening::Opening::new(bits, mode).open(path)?;
        let file = OpenFile::new(file, path.to_owned());
        let name = self.handles.keep(Handle::File(file))?;
        Ok(Reply::answer(Answer::Handle, id).text(&name))
    }
}
