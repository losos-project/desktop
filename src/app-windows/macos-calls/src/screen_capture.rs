//! ScreenCaptureKit: what there is to capture, and streams of it.

mod configuration;
mod receiver;
mod screenshot;
mod shareable;
mod stream;

pub use configuration::Configuration;
pub use receiver::{Pictures, Sample};
pub use shareable::{Display, Shareable, Window};
pub use stream::Stream;
