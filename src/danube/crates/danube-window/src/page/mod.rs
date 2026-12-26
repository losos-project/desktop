//! The page: `WebKit`'s last frame for the active tab, drawn over the window's
//! middle, and the input over it.

mod draw;
mod input;
mod listeners;

pub use draw::Draw;
pub use input::PageInput;
