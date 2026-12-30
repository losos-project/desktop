//! VideoToolbox: pictures to H.264.

mod encoded;
mod encoder;
mod session;
#[cfg(test)]
mod tests;

pub use encoded::Encoded;
pub use encoder::{Encoder, Settings};
