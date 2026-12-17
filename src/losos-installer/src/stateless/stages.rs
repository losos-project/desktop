//! The stages an install of LosOS's layout lists on the page.
use losos_install_core::Activity;

/// The stages the page lists, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Prepare,
    Format,
    Seal,
    Install,
    Finish,
}

impl Stage {
    /// Every stage; the seal only where a chip is sealed to.
    #[must_use]
    pub fn all(seal: bool) -> Vec<Stage> {
        [
            Stage::Prepare,
            Stage::Format,
            Stage::Seal,
            Stage::Install,
            Stage::Finish,
        ]
        .into_iter()
        .filter(|s| seal || *s != Stage::Seal)
        .collect()
    }

    /// What the page says while it runs.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Stage::Prepare => "Preparing the install",
            Stage::Format => "Partitioning and encrypting the disk",
            Stage::Seal => "Sealing the disk key to the TPM",
            Stage::Install => "Copying the system",
            Stage::Finish => "Finishing",
        }
    }

    pub(crate) fn of(activity: Activity) -> Stage {
        match activity {
            Activity::Fetch => Stage::Prepare,
            Activity::Format => Stage::Format,
            Activity::Seal => Stage::Seal,
            Activity::Mount | Activity::Install => Stage::Install,
            Activity::Lay => Stage::Finish,
        }
    }
}
