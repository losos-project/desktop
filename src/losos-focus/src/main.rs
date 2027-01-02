//! Focus mode: while a game, an editor for 3D, video or music, or any window
//! that fills the screen is open, what the desktop runs in the background
//! waits (docs/focus-mode.md).
//!
//!     losos-focus start [--by HOLDER] [<unit>...]     (the person, GameMode, derisk)
//!     losos-focus stop [--by HOLDER] | status
//!     losos-focus system pause <unit>...              (root, losos-focus@.service)
//!     losos-focus system hold <user>                  (root, losos-focus@.service)
//!     losos-focus system resume                       (root, losos-focus@.service)
//!
//! GameMode runs `start` when the first program asks it for focus and
//! `stop` when the last one has gone (focus.nix), and derisk does while a
//! window fills the screen (fullscreen.nix). `start` freezes the
//! person's background.slice, stops the person's units it is given, and
//! starts losos-focus@<user>.service, which does the same for the system:
//! it freezes losos-background.slice and stops its units, for a game also
//! Ollama, whose memory it wants. `stop` and `resume` undo it once nobody
//! else holds focus.
//!
//! The units stopped are mostly the timers of the work in the slices:
//! systemd refuses to start a unit in a frozen slice, so a timer firing
//! mid-game would fail its run. Stopped, it fires again once started, at
//! once for one that counts from its last run or keeps a stamp.

mod person;
mod system;
mod units;

use losos_focus::Holder;
use losos_trace::Stderr;
use miette::{bail, miette};

use person::Person;
use system::System;

fn main() -> miette::Result<()> {
    Stderr::init("info");

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let by = |name: &str| {
        Holder::named(name).ok_or_else(|| miette!("nobody called {name:?} holds focus"))
    };
    match args.as_slice() {
        ["start", "--by", holder, units @ ..] => Person::here()?.start(by(holder)?, units),
        ["start", units @ ..] => Person::here()?.start(Holder::Hand, units),
        ["stop", "--by", holder] => Person::here()?.stop(by(holder)?),
        ["stop"] => Person::here()?.stop(Holder::Hand),
        ["status"] => Person::here()?.status(),
        ["system", "pause", units @ ..] => System::pause(units),
        ["system", "hold", user] => System::hold(user),
        ["system", "resume"] => System::resume(),
        _ => {
            bail!(
                "usage: losos-focus start [--by HOLDER] [<unit>...] | stop [--by HOLDER] | status\n       \
             losos-focus system pause <unit>... | hold <user> | resume"
            );
        }
    }
}
