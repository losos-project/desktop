//! virglrenderer, which runs the Vulkan commands of Windows' programs on the
//! PC's graphics card, each program's in a process of its own.

mod calls;
mod commands;
mod failure;

use std::cell::RefCell;
use std::ffi::{c_int, c_void};
use std::os::fd::{AsFd, IntoRawFd, OwnedFd};
use std::path::Path;
use std::ptr;

use calls::{Callbacks, Commands, File, Flag, Import};
pub use commands::Retired;
pub use failure::Failure;

/// How the renderer takes memory in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Memory {
    /// For itself, to read commands from and to write answers to.
    Commands,
    /// For the card.
    Card,
}

/// The renderer. A process has one at most, on one thread.
#[derive(Debug)]
pub struct Renderer {
    /// What virglrenderer's callback adds to, at an address that stays.
    retired: Box<RefCell<Vec<Retired>>>,
    /// Where virglrenderer finds them for as long as it runs.
    _callbacks: Box<Callbacks>,
    /// Keeps the renderer on the thread that made it, as virglrenderer asks.
    thread: std::marker::PhantomData<*const ()>,
}

impl Renderer {
    /// How many rings a program can have, and fences are counted for.
    #[must_use]
    pub const fn rings() -> u32 {
        64
    }

    /// virglrenderer keeps what it knows once for the whole process. So only
    /// the first thread may start it, and it refuses a second one itself.
    ///
    /// # Errors
    /// If this is another thread, or virglrenderer cannot start or runs.
    pub fn start() -> Result<Self, Failure> {
        if !Self::on_first_thread() {
            return Err(Failure::OtherThread);
        }
        let callbacks = Box::<Callbacks>::default();
        let retired = Box::<RefCell<Vec<Retired>>>::default();
        let cookie = ptr::from_ref(&*retired).cast_mut().cast::<c_void>();
        // SAFETY: the cookie and the callbacks outlive the renderer, which
        // `drop` ends before the boxes go. No other thread comes here.
        let answer =
            unsafe { calls::virgl_renderer_init(cookie, Flag::all(), &raw const *callbacks) };
        Failure::check("start", answer)?;
        Ok(Self {
            retired,
            _callbacks: callbacks,
            thread: std::marker::PhantomData,
        })
    }

    /// Linux names this thread as `PROCESS/task/THREAD`, and the first one
    /// has its process's number.
    fn on_first_thread() -> bool {
        std::fs::read_link("/proc/thread-self").is_ok_and(|name| {
            name.parent().and_then(|task| task.parent()) == name.file_name().map(Path::new)
        })
    }

    /// What the renderer can do, as a program's Vulkan driver reads it.
    #[must_use]
    pub fn abilities(&self) -> Vec<u8> {
        let (mut version, mut size) = (0, 0);
        // SAFETY: both numbers are ours, and virglrenderer writes them alone.
        unsafe {
            calls::virgl_renderer_get_cap_set(
                Commands::Venus as u32,
                &raw mut version,
                &raw mut size,
            );
        }
        let mut abilities = vec![0; size as usize];
        // SAFETY: the buffer has the size that virglrenderer named.
        unsafe {
            calls::virgl_renderer_fill_caps(
                Commands::Venus as u32,
                version,
                abilities.as_mut_ptr().cast(),
            );
        }
        abilities
    }

    /// Starts a process for a program's commands.
    ///
    /// # Errors
    /// If virglrenderer cannot.
    pub fn open(&self, program: u32, name: &str) -> Result<(), Failure> {
        let length = u32::try_from(name.len()).map_err(|_| Failure::TooLong)?;
        // SAFETY: the name is as long as it is said to be, and is copied.
        let answer = unsafe {
            calls::virgl_renderer_context_create_with_flags(
                program,
                Commands::Venus as u32,
                length,
                name.as_ptr().cast(),
            )
        };
        Failure::check("open a program", answer)
    }

    pub fn close(&self, program: u32) {
        // SAFETY: a number that no program has is passed over.
        unsafe { calls::virgl_renderer_context_destroy(program) };
    }

    /// Gives a program the memory behind `file`, `size` bytes of it, by the
    /// number that its commands name it by.
    ///
    /// # Errors
    /// If another memory has that number, or none can have it.
    pub fn give(
        &self,
        program: u32,
        resource: u32,
        memory: (Memory, OwnedFd),
        size: u64,
    ) -> Result<(), Failure> {
        let number = c_int::try_from(resource).map_err(|_| Failure::TooLong)?;
        let program = program.cast_signed();
        let kind = match memory.0 {
            Memory::Commands => File::Shared,
            Memory::Card => File::DmaBuf,
        };
        let import = Import::new(resource, kind, memory.1.as_fd(), size);
        // SAFETY: the structure is virglrenderer's, and the file is open.
        let answer = unsafe { calls::virgl_renderer_resource_import_blob(&raw const import) };
        Failure::check("take memory in", answer)?;
        // virglrenderer closes the file with the resource.
        let _ = memory.1.into_raw_fd();
        // SAFETY: the resource was made above; an unknown program is passed
        // over.
        unsafe { calls::virgl_renderer_ctx_attach_resource(program, number) };
        Ok(())
    }

    /// Takes memory back from a program. The card may still need it.
    pub fn take(&self, program: u32, resource: u32) {
        let Ok(number) = c_int::try_from(resource) else {
            return;
        };
        // SAFETY: virglrenderer passes over numbers that nothing has.
        unsafe {
            calls::virgl_renderer_ctx_detach_resource(program.cast_signed(), number);
            calls::virgl_renderer_resource_unref(resource);
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // SAFETY: the renderer was started, and nothing uses it after this.
        unsafe { calls::virgl_renderer_cleanup(ptr::null_mut()) };
    }
}
