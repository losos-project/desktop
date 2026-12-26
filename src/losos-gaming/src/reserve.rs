//! Which card goes to the gaming machine, kept across boots.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use miette::{bail, IntoDiagnostic, Result};

use crate::gpu::Gpu;

/// The file that names the card, which only root writes.
pub struct Reservation;

impl Reservation {
    fn path() -> &'static Path {
        Path::new("/var/lib/losos-gaming/gpu")
    }

    /// The reserved card's address.
    #[must_use]
    pub fn read() -> Option<String> {
        let text = fs::read_to_string(Self::path()).ok()?;
        Some(text.trim().to_owned()).filter(|s| !s.is_empty())
    }

    /// Reserves the card at `address`, one of `gpus`, or none.
    ///
    /// # Errors
    /// Not root, no such card, or one that cannot go.
    pub fn change(address: &str, gpus: &[Gpu]) -> Result<()> {
        if address != "none" {
            Self::check(address, gpus)?;
        }
        if fs::metadata("/proc/self").into_diagnostic()?.uid() != 0 {
            bail!(
                "only an administrator reserves a card, with \
                 `losos-system start losos-gaming-reserve@{address}`"
            );
        }
        if address == "none" {
            return match fs::remove_file(Self::path()) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e).into_diagnostic(),
                _ => Ok(()),
            };
        }
        if let Some(dir) = Self::path().parent() {
            fs::create_dir_all(dir).into_diagnostic()?;
        }
        fs::write(Self::path(), format!("{address}\n")).into_diagnostic()?;
        tracing::info!(address, "goes to the gaming machine from the next boot");
        Ok(())
    }

    /// Whether the card at `address` can go to a machine.
    fn check(address: &str, gpus: &[Gpu]) -> Result<()> {
        let Some(card) = gpus.iter().find(|g| g.function.address == address) else {
            bail!("{address} is not a graphics card on this PC");
        };
        if let Err(why) = &card.takes {
            bail!("{address} cannot go to a machine: {why}");
        }
        if gpus.len() < 2 {
            bail!("this PC has one graphics card, which the desktop needs");
        }
        Ok(())
    }
}
