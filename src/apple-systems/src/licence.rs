//! Apple's licence, which allows its systems on its own devices only: the
//! person is told once, and decides.

use std::{fs, process::Command};

use crate::{places::Places, system::System};

/// The question on a card that waits for the person.
pub struct Licence;

impl Licence {
    /// Goes on with the person's yes, given now or before.
    pub fn agree(system: System, places: &Places) -> Result<(), String> {
        if Self::is_settled(places) {
            return Ok(());
        }
        let name = system.name();
        let title = "This PC is not made by Apple";
        let why = format!(
            "Apple's licence allows {name} only on Apple's own devices, so running it here \
             breaks that licence."
        );
        let answer = Command::new("notify-send")
            .args([
                &format!("--app-name={name}"),
                "--icon=computer",
                "--expire-time=0",
            ])
            .arg(format!("--action=yes=Set up {name} anyway"))
            .args(["--action=no=Cancel", title, &why])
            .output()
            .map_err(|error| format!("notify-send would not run: {error}"))?;
        if answer.stdout.trim_ascii() != b"yes" {
            return Err(Self::declined(system));
        }
        fs::write(places.accepted(), "").map_err(|error| error.to_string())
    }

    /// Whether there is nothing to ask, or no longer.
    pub fn is_settled(places: &Places) -> bool {
        places.accepted().exists()
            || fs::read_to_string("/sys/class/dmi/id/sys_vendor")
                .is_ok_and(|vendor| vendor.trim() == "Apple Inc.")
    }

    fn declined(system: System) -> String {
        format!("{} was not set up, as you chose.", system.name())
    }
}
