use std::io;
use std::ptr;

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};

/// Windows' own random numbers.
#[derive(Clone, Copy, Debug)]
pub struct Random;

impl Random {
    /// # Errors
    /// If Windows has none.
    pub fn bytes<const N: usize>() -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        let size = u32::try_from(N).map_err(io::Error::other)?;
        // SAFETY: the buffer is ours and as long as it is said to be.
        let status = unsafe {
            BCryptGenRandom(
                ptr::null_mut(),
                bytes.as_mut_ptr(),
                size,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status < 0 {
            return Err(io::Error::other("Windows gives no random numbers"));
        }
        Ok(bytes)
    }
}
