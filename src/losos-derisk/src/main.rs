//! Starts derisk from its Flatpak, or the image's copy where that is missing,
//! older or broken (docs/derisk-from-flatpak.md):
//!
//!     losos-derisk hold --image <package> --glibc <version>
//!     losos-derisk run [--watch] [--as-root] --image <package> <program> [<argument>...]
//!     losos-derisk failed

mod call;
mod copy;
mod crashes;
mod hold;
mod place;
mod run;
mod version;

use losos_trace::Stderr;

use call::Call;
use place::Place;

fn main() -> miette::Result<()> {
    Stderr::init("info");
    let place = Place::default();
    match Call::parse(std::env::args_os().skip(1))? {
        Call::Hold(hold) => hold.keep(&place),
        Call::Run(run) => run.start(&place),
        Call::Failed => place.fail(std::env::var("SERVICE_RESULT").ok().as_deref()),
    }
}
