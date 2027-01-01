//! The instances that are on the network, but of which nobody could say yet
//! what they are.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::Instance;

/// Instances to ask about once more. resolved names each one once, when it
/// appears, so one that could not be told apart then, as the network or
/// resolved was not ready, would stay unseen until its box restarts.
#[derive(Debug, Default)]
pub struct Unsure(BTreeMap<Instance, (u32, Option<Instant>)>);

impl Unsure {
    /// How long after the first try the second is. Each later one waits twice
    /// as long as the one before it.
    const fn first() -> Duration {
        Duration::from_secs(2)
    }

    /// The last try is a little over four minutes after the first.
    const fn tries() -> u32 {
        7
    }

    /// `instance` was asked about at `now`, and it is still not known.
    pub fn ask_again(&mut self, instance: Instance, now: Instant) {
        let (tries, due) = self.0.entry(instance).or_default();
        *due = (*tries < Self::tries()).then(|| now + Self::first() * 2_u32.pow(*tries));
        *tries += 1;
    }

    /// `instance` is known now, or gone.
    pub fn forget(&mut self, instance: &Instance) {
        self.0.remove(instance);
    }

    /// When the next one is to be asked about, if any is.
    #[must_use]
    pub fn due(&self) -> Option<Instant> {
        self.0.values().filter_map(|(_, due)| *due).min()
    }

    /// The one to ask about at `now`, which then waits for
    /// [`Unsure::ask_again`] or [`Unsure::forget`].
    pub fn next(&mut self, now: Instant) -> Option<Instance> {
        let is_due = |due: &Option<Instant>| due.is_some_and(|due| due <= now);
        let (instance, (_, due)) = self.0.iter_mut().find(|(_, (_, due))| is_due(due))?;
        *due = None;
        Some(instance.clone())
    }
}
