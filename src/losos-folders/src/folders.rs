//! The kernel's side: each request goes to the view, once the person has let
//! the app have the folder it is about.

use std::ffi::OsStr;
use std::path::Path;

use fuser::{FileHandle, Filesystem, INodeNo, LockOwner, Mode, OpenFlags, Owner};
use fuser::{RenameFlags, Request, SecurityContext, SetAttr, WriteFlags};
use fuser::{ReplyAttr, ReplyCreate, ReplyData, ReplyDirectory, ReplyEmpty, ReplyEntry};
use fuser::{ReplyOpen, ReplyStatfs, ReplyWrite};

use crate::gate::Folders;
use crate::settle::Settle;
use crate::view::View;

impl Filesystem for Folders {
    fn lookup(&self, by: &Request, at: INodeNo, name: &OsStr, reply: ReplyEntry) {
        let name = name.to_owned();
        self.answer(by, [at], reply, move |view| view.lookup(at.0, &name));
    }

    fn forget(&self, _: &Request, number: INodeNo, times: u64) {
        self.view().forget(number.0, times);
    }

    fn getattr(&self, _: &Request, at: INodeNo, _: Option<FileHandle>, reply: ReplyAttr) {
        reply.settle(self.view().known_attr(at.0));
    }

    fn setattr(
        &self,
        by: &Request,
        at: INodeNo,
        to: SetAttr,
        open: Option<FileHandle>,
        _: bool,
        reply: ReplyAttr,
    ) {
        let work = move |view: &View| view.change(at.0, &to, open.map(|open| open.0));
        self.answer(by, [at], reply, work);
    }

    fn readlink(&self, by: &Request, at: INodeNo, reply: ReplyData) {
        self.answer(by, [at], reply, move |view| view.link_target(at.0));
    }

    fn mkdir(
        &self,
        by: &Request,
        at: INodeNo,
        name: &OsStr,
        mode: Mode,
        _: Mode,
        _: Owner,
        _: &[SecurityContext<'_>],
        reply: ReplyEntry,
    ) {
        let name = name.to_owned();
        let work = move |view: &View| view.make_folder(at.0, &name, mode.bits());
        self.answer(by, [at], reply, work);
    }

    fn unlink(&self, by: &Request, at: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        let name = name.to_owned();
        let work = move |view: &View| view.remove(at.0, &name, false);
        self.answer(by, [at], reply, work);
    }

    fn rmdir(&self, by: &Request, at: INodeNo, name: &OsStr, reply: ReplyEmpty) {
        let name = name.to_owned();
        let work = move |view: &View| view.remove(at.0, &name, true);
        self.answer(by, [at], reply, work);
    }

    fn symlink(
        &self,
        by: &Request,
        at: INodeNo,
        name: &OsStr,
        target: &Path,
        _: Owner,
        _: &[SecurityContext<'_>],
        reply: ReplyEntry,
    ) {
        let (name, target) = (name.to_owned(), target.to_owned());
        let work = move |view: &View| view.make_link(at.0, &name, &target);
        self.answer(by, [at], reply, work);
    }

    fn rename(
        &self,
        by: &Request,
        at: INodeNo,
        name: &OsStr,
        into: INodeNo,
        to: &OsStr,
        how: RenameFlags,
        _: Option<Owner>,
        reply: ReplyEmpty,
    ) {
        let (name, to) = (name.to_owned(), to.to_owned());
        let work = move |view: &View| view.rename((at.0, &name), (into.0, &to), how);
        self.answer(by, [at, into], reply, work);
    }

    fn open(&self, by: &Request, at: INodeNo, how: OpenFlags, _: bool, reply: ReplyOpen) {
        self.answer(by, [at], reply, move |view| view.open(at.0, how));
    }

    fn create(
        &self,
        by: &Request,
        at: INodeNo,
        name: &OsStr,
        mode: Mode,
        _: Mode,
        how: OpenFlags,
        _: bool,
        _: Owner,
        _: &[SecurityContext<'_>],
        reply: ReplyCreate,
    ) {
        let name = name.to_owned();
        let work = move |view: &View| view.create((at.0, &name), mode.bits(), how);
        self.answer(by, [at], reply, work);
    }

    fn read(
        &self,
        _: &Request,
        at: INodeNo,
        open: FileHandle,
        from: u64,
        size: u32,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyData,
    ) {
        reply.settle(self.view().read((at.0, open.0), from, size));
    }

    fn write(
        &self,
        _: &Request,
        at: INodeNo,
        open: FileHandle,
        from: u64,
        data: &[u8],
        _: WriteFlags,
        _: OpenFlags,
        _: Option<LockOwner>,
        reply: ReplyWrite,
    ) {
        reply.settle(self.view().write((at.0, open.0), from, data));
    }

    fn release(
        &self,
        _: &Request,
        _: INodeNo,
        open: FileHandle,
        _: OpenFlags,
        _: Option<LockOwner>,
        _: bool,
        reply: ReplyEmpty,
    ) {
        reply.settle(self.view().close(open.0));
    }

    fn fsync(&self, _: &Request, _: INodeNo, open: FileHandle, data: bool, reply: ReplyEmpty) {
        reply.settle(self.view().sync(open.0, data));
    }

    fn opendir(&self, by: &Request, at: INodeNo, _: OpenFlags, reply: ReplyOpen) {
        self.answer(by, [at], reply, move |view| view.open_folder(at.0));
    }

    fn readdir(&self, _: &Request, _: INodeNo, at: FileHandle, from: u64, reply: ReplyDirectory) {
        reply.settle(self.view().names(at.0, from));
    }

    fn releasedir(&self, _: &Request, _: INodeNo, at: FileHandle, _: OpenFlags, reply: ReplyEmpty) {
        reply.settle(self.view().close(at.0));
    }

    fn statfs(&self, _: &Request, at: INodeNo, reply: ReplyStatfs) {
        reply.settle(self.view().space(at.0));
    }
}
