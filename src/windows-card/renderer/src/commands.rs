use std::ffi::c_int;
use std::num::NonZeroU64;
use std::os::fd::BorrowedFd;

use crate::calls;
use crate::{Failure, Renderer};

/// Commands on a ring are done, up to the ones with this fence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Retired {
    program: u32,
    ring: u32,
    fence: u64,
}

impl Retired {
    pub(crate) const fn new(program: u32, ring: u32, fence: u64) -> Self {
        Self {
            program,
            ring,
            fence,
        }
    }

    #[must_use]
    pub const fn program(&self) -> u32 {
        self.program
    }

    #[must_use]
    pub const fn ring(&self) -> u32 {
        self.ring
    }

    #[must_use]
    pub const fn fence(&self) -> u64 {
        self.fence
    }
}

impl Renderer {
    /// Runs commands. With a fence, [`Renderer::retired`] has it once they
    /// and all before them on that ring are done.
    ///
    /// # Errors
    /// If the program's process is gone, or there is no such ring.
    pub fn submit(
        &self,
        program: u32,
        commands: &[u8],
        ring: u32,
        fence: Option<NonZeroU64>,
    ) -> Result<(), Failure> {
        // virglrenderer asks for whole numbers of four bytes, aligned.
        let mut words: Vec<u32> = commands
            .as_chunks()
            .0
            .iter()
            .map(|word| u32::from_ne_bytes(*word))
            .collect();
        let count = c_int::try_from(words.len()).map_err(|_| Failure::TooLong)?;
        if ring >= Self::rings() {
            return Err(Failure::NoSuchRing);
        }
        // SAFETY: the buffer is aligned and as long as it is said to be.
        let answer = unsafe {
            calls::virgl_renderer_submit_cmd(
                words.as_mut_ptr().cast(),
                program.cast_signed(),
                count,
            )
        };
        Failure::check("submit commands", answer)?;
        let Some(fence) = fence else {
            return Ok(());
        };
        // SAFETY: only numbers go in.
        let answer =
            unsafe { calls::virgl_renderer_context_create_fence(program, 0, ring, fence.get()) };
        Failure::check("make a fence", answer)
    }

    /// Can be read when a program may have a fence that is done.
    #[must_use]
    pub fn bell(&self, program: u32) -> Option<BorrowedFd<'_>> {
        // SAFETY: only a number goes in.
        let file = unsafe { calls::virgl_renderer_context_get_poll_fd(program) };
        // SAFETY: virglrenderer keeps it open until the program is closed;
        // the caller polls it before that.
        (file >= 0).then(|| unsafe { BorrowedFd::borrow_raw(file) })
    }

    /// The fences of these programs that are done since the last time.
    pub fn retired(&self, programs: impl IntoIterator<Item = u32>) -> Vec<Retired> {
        for program in programs {
            // SAFETY: only a number goes in. The callback runs inside.
            unsafe { calls::virgl_renderer_context_poll(program) };
        }
        self.retired.take()
    }
}
