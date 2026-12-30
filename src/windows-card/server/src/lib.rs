//! In Windows, the way from programs to the PC's graphics card
//! (docs/windows-graphics.md): which program has what memory, and what each
//! side is told of it. The program around it has the pipes and threads.

mod card;
mod client;
mod heap;
mod machine;

pub use card::Card;
pub use machine::Machine;
