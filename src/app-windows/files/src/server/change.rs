//! The requests that change something and answer only how it went.

use std::fs;

use super::Server;
use crate::{attributes::Attributes, codes::Request, packet::Packet, place::Place, status::Status};

impl Server {
    pub(super) fn change(&mut self, what: Request, packet: &mut Packet) -> Result<(), Status> {
        match what {
            Request::Close => return self.handles.close(packet.text()?),
            Request::Write => {
                let file = self.handles.file(packet.text()?)?;
                file.write(packet.long()?, packet.text()?)?;
            }
            Request::SetStat => {
                let place = Place::of(packet.text()?)?;
                Attributes::read(packet)?.apply(place.path()?)?;
            }
            Request::SetHandleStat => {
                let file = self.handles.file(packet.text()?)?;
                Attributes::read(packet)?.apply_open(file.file(), file.path())?;
            }
            Request::Remove => fs::remove_file(Place::of(packet.text()?)?.path()?)?,
            Request::MakeFolder => fs::create_dir(Place::of(packet.text()?)?.path()?)?,
            Request::RemoveFolder => fs::remove_dir(Place::of(packet.text()?)?.path()?)?,
            Request::Rename => {
                let (from, to) = Self::two(packet)?;
                // In this version of SFTP nothing is replaced.
                if fs::symlink_metadata(to.path()?).is_ok() {
                    return Err(Status::Failed("there is one of that name".to_owned()));
                }
                fs::rename(from.path()?, to.path()?)?;
            }
            // OpenSSH has these two the other way round than the standard,
            // and so has everything that talks to it.
            Request::MakeLink => {
                let target = packet.text()?;
                Place::link(target, Place::of(packet.text()?)?.path()?)?;
            }
            Request::Extended => return self.extended(packet),
            _ => return Err(Status::Unsupported),
        }
        Ok(())
    }

    fn extended(&self, packet: &mut Packet) -> Result<(), Status> {
        match packet.text()? {
            b"posix-rename@openssh.com" => {
                let (from, to) = Self::two(packet)?;
                fs::rename(from.path()?, to.path()?)?;
            }
            b"hardlink@openssh.com" => {
                let (from, to) = Self::two(packet)?;
                fs::hard_link(from.path()?, to.path()?)?;
            }
            b"fsync@openssh.com" => self.handles.file(packet.text()?)?.file().sync_all()?,
            _ => return Err(Status::Unsupported),
        }
        Ok(())
    }

    fn two(packet: &mut Packet) -> Result<(Place, Place), Status> {
        Ok((Place::of(packet.text()?)?, Place::of(packet.text()?)?))
    }
}
