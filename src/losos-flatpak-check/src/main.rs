//! Checks every app of a Flatpak remote against the allocator that is
//! preloaded into the runtime (docs/flatpak-remote.md), without running it.
//!
//! `plan` divides the remotes into parts of similar size, `scan` installs
//! one part's apps and writes down what their programs say about memory,
//! and `report` judges all of it against the allocator. `look` does the
//! last two for folders that are already here.

mod app;
mod catalogue;
mod elf;
mod function;
mod judge;
mod plan;
mod report;
mod scan;
mod verdict;

use std::path::Path;

use miette::{Result, miette};

use crate::{plan::Plan, report::Report, scan::Scan};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["plan", out, remotes @ ..] if !remotes.is_empty() => {
            Plan::make(remotes)?.write(Path::new(out))
        }
        ["scan", plan, part, facts] => {
            Scan::new(Path::new(facts))?.run(Plan::read(Path::new(plan))?.part(part)?)
        }
        ["report", plan, preload, facts, out] => Report::judge(
            &Plan::read(Path::new(plan))?,
            Path::new(preload),
            Path::new(facts),
        )?
        .publish(Path::new(out)),
        ["look", preload, apps @ ..] if !apps.is_empty() => Report::look(Path::new(preload), apps),
        _ => Err(miette!(
            "usage: losos-flatpak-check plan PLAN REMOTE...\n\
             \x20      losos-flatpak-check scan PLAN PART FACTS\n\
             \x20      losos-flatpak-check report PLAN PRELOAD FACTS OUT\n\
             \x20      losos-flatpak-check look PRELOAD APP_FOLDER..."
        )),
    }
}
