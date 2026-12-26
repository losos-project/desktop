//! What a screenshot can be of.

use zvariant::Value;

/// The Screenshot portal's targets that derisk has. It has no windows: in
/// the portal machine it can't tell where one is on the host's screen.
#[derive(Clone, Copy)]
#[repr(u32)]
pub(crate) enum Target {
    Screen = 1,
    /// What the person frames.
    Area = 4,
}

impl Target {
    /// All of them, as the portal's `AvailableTargets`.
    pub(crate) fn available() -> u32 {
        Target::Screen as u32 | Target::Area as u32
    }

    /// Whether `value` names exactly one of them.
    pub(crate) fn known(value: &Value) -> bool {
        [Target::Screen, Target::Area]
            .iter()
            .any(|target| *value == Value::U32(*target as u32))
    }
}
