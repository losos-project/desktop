//! Who may use the smart card readers: the machine that holds them, and the
//! person at the seat.

/// Which machine holds the smart card readers. One machine at a time: a
/// card keeps what a PIN unlocked until it is reset, so a second machine
/// sharing the reader could use a card the first one had unlocked. The
/// machine holding them keeps them while it has a connection open, and the
/// next to ask gets them once it has none.
#[derive(Debug, Default)]
pub struct Lease {
    holder: Option<(String, usize)>,
}

impl Lease {
    /// Takes a connection for `machine`, if the readers are free or it holds
    /// them already.
    pub fn take(&mut self, machine: &str) -> bool {
        match &mut self.holder {
            Some((holder, count)) if holder == machine => {
                *count += 1;
                true
            }
            Some(_) => false,
            None => {
                self.holder = Some((machine.to_owned(), 1));
                true
            }
        }
    }

    /// Gives back one of `machine`'s connections.
    pub fn give_back(&mut self, machine: &str) {
        if let Some((holder, count)) = &mut self.holder {
            if holder == machine {
                *count -= 1;
                if *count == 0 {
                    self.holder = None;
                }
            }
        }
    }

    #[must_use]
    pub fn holder(&self) -> Option<&str> {
        self.holder.as_ref().map(|(m, _)| m.as_str())
    }
}

/// The user at seat0's active session, from logind's
/// `/run/systemd/seats/seat0` as `seat`: the person sitting at the
/// computer, whom pcscd also lets at the readers.
#[must_use]
pub fn active_uid(seat: &str) -> Option<u32> {
    seat.lines()
        .find_map(|line| line.strip_prefix("ACTIVE_UID="))
        .and_then(|uid| uid.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_machine_holds_the_readers() {
        let mut lease = Lease::default();
        assert!(lease.take("work"));
        assert!(lease.take("work"));
        assert!(!lease.take("play"));
        lease.give_back("work");
        assert!(!lease.take("play"));
        lease.give_back("play");
        assert_eq!(lease.holder(), Some("work"));
        lease.give_back("work");
        assert_eq!(lease.holder(), None);
        assert!(lease.take("play"));
    }

    #[test]
    fn the_person_at_the_seat() {
        let seat = "# This is private data. Do not parse.\nIS_SEAT0=1\nCAN_MULTI_SESSION=1\nACTIVE=c2\nACTIVE_UID=60514\nSESSIONS=c2 3\n";
        assert_eq!(active_uid(seat), Some(60514));
        // Nobody signed in: the login screen's session has no person.
        assert_eq!(active_uid("IS_SEAT0=1\nCAN_MULTI_SESSION=1\n"), None);
    }
}
