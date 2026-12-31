//! Opens apps from Flathub on stock Flatpak and on LosOS's, in CI
//! (docs/app-trial.md). `plan` divides the most popular apps over jobs, `try`
//! opens one job's, and `report` puts the results together. `packages` and
//! `system` do the same for Ubuntu's and Fedora's apps
//! (docs/linux-app-trial.md). `session` and `watch` are what both start.

mod account;
mod app;
mod cause;
mod computer;
mod hardened;
mod kit;
mod plan;
mod program;
mod report;
mod result;
mod screen;
mod seen;
mod session;
mod store;
mod system;
mod trial;
mod way;

use std::{error::Error, path::Path, process::ExitCode};

/// Every failure here ends the job, and only has to be read.
type Failure = Box<dyn Error + Send + Sync>;

/// What this program is told to do.
struct Task;

impl Task {
    fn run(args: &[&str]) -> Result<(), Failure> {
        match args {
            ["plan", popular, count, jobs] => {
                plan::Plan::divide(Path::new(popular), count.parse()?, jobs.parse()?)
            }
            ["try", kit, work, accounts, out, apps @ ..] if !apps.is_empty() => {
                computer::Computer::default().check()?;
                let stage = trial::Stage::set(Path::new(kit), Path::new(work), Path::new(out))?;
                stage.open_all(apps, accounts.parse()?)
            }
            ["session", out, app @ ..] => Err(session::Session::start(out, app)),
            ["watch", out, app @ ..] => session::Watch::over(out, app),
            ["packages", lists, makers, count, each, named @ ..] => {
                let choice = system::Choice::read(Path::new(lists), Path::new(makers))?;
                choice.divide(count.parse()?, each.parse()?, named)
            }
            ["system", name, kit, out, packages @ ..] if !packages.is_empty() => {
                let machine = system::Machine::of(system::System::named(name)?, Path::new(kit))?;
                system::Stage::set(machine, Path::new(out))?.open_all(packages)
            }
            ["cause", results, out, tried @ ..] => cause::Cause::pick(Path::new(results), tried)?
                .map_or(Ok(()), |cause| cause.write(Path::new(out))),
            ["report", results, out] => {
                report::Report::read(Path::new(results))?.write(Path::new(out))
            }
            _ => Err("usage: app-trial plan POPULAR COUNT JOBS\n\
                 \x20      app-trial try KIT WORK ACCOUNTS OUT APP...\n\
                 \x20      app-trial packages LISTS MAKERS COUNT EACH [NAMED...]\n\
                 \x20      app-trial system ubuntu|fedora KIT OUT PACKAGE...\n\
                 \x20      app-trial report RESULTS OUT\n\
                 \x20      app-trial cause RESULTS.JSON OUT TRIED..."
                .into()),
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match Task::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("app-trial: {failure}");
            ExitCode::FAILURE
        }
    }
}
