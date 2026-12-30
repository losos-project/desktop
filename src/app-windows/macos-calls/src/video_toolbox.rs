//! VideoToolbox: pictures to H.264.

mod encoded;
mod encoder;
mod session;
mod settings;
#[cfg(test)]
mod tests;

pub use encoded::Encoded;
pub use encoder::Encoder;
pub use settings::Settings;
