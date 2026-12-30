use std::io;

use windows_card_protocol::Cookie;

/// What the server needs of Windows, which its tests stand in for.
pub trait Machine {
    /// Memory in large pages.
    type Section;
    /// A program that is given memory.
    type Program;

    /// New memory, all zero.
    ///
    /// # Errors
    /// If Windows has not enough.
    fn section(&self, size: u64) -> io::Result<Self::Section>;

    /// Writes one cookie at the start of each large page.
    ///
    /// # Errors
    /// If the memory cannot be written.
    fn mark(&self, section: &Self::Section, cookies: &[Cookie]) -> io::Result<()>;

    /// The number that `program` has this memory by.
    ///
    /// # Errors
    /// If the program ended.
    fn share(&self, section: &Self::Section, program: &Self::Program) -> io::Result<u64>;

    /// How much memory Windows has left.
    ///
    /// # Errors
    /// If Windows does not say.
    fn left(&self) -> io::Result<u64>;

    /// # Errors
    /// If Windows has no random numbers.
    fn random(&self) -> io::Result<Cookie>;
}
