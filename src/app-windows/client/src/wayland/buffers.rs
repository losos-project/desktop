//! The shared memory a window's pictures are copied into.

use smithay_client_toolkit::reexports::client::protocol::wl_shm::Format;
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};

use crate::frames::memory::{Memory, Share};

/// One window's buffers: the one on screen, and those the compositor is
/// done with, to draw the next picture into.
#[derive(Default)]
pub struct Buffers(Vec<(Buffer, Share)>);

impl Buffers {
    /// A buffer the compositor is done with, of this size, or a new one,
    /// and its bytes. Buffers of an old size go.
    pub fn free<'a>(
        &'a mut self,
        pool: &'a mut SlotPool,
        memory: &Memory,
        width: i32,
        height: i32,
        stride: i32,
    ) -> Result<(&'a Buffer, &'a mut [u8]), String> {
        self.0
            .retain(|(b, _)| b.height() == height && b.stride() == stride);
        let free = self.0.iter().position(|(b, _)| b.canvas(pool).is_some());
        let index = if let Some(index) = free {
            index
        } else {
            let share = usize::try_from(i64::from(stride) * i64::from(height))
                .ok()
                .and_then(|bytes| memory.reserve(bytes))
                .ok_or("the guest's windows take all they may")?;
            let (buffer, _) = pool
                .create_buffer(width, height, stride, Format::Xrgb8888)
                .map_err(|e| e.to_string())?;
            self.0.push((buffer, share));
            self.0.len() - 1
        };
        let buffer = &self.0[index].0;
        let canvas = buffer.canvas(pool).ok_or("the buffer is in use")?;
        Ok((buffer, canvas))
    }
}
