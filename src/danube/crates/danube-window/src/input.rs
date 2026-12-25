//! The window's input, turned from GPUI's events into what WPE's view
//! takes ([`danube_shared::input`]).

mod keys;
mod pointer;

pub use danube_shared::input::Input;
pub use keys::Keys;
pub use pointer::Pointer;
