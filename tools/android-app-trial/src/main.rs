//! Opens Android apps in the virtual Pixel as LosOS opens them, in CI
//! (docs/android-app-trial.md). `plan` picks the most downloaded apps and
//! divides them over jobs, `try` opens one job's, `report` puts the jobs'
//! results together and `cause` picks what a coding agent looks at next.

mod cause;
mod log;
mod phone;
mod plan;
mod popular;
mod program;
mod report;
mod result;
mod store;
mod trial;
mod window;
mod windows;

use std::{error::Error, path::Path, process::ExitCode};

/// Every failure here ends the job, and only has to be read.
type Failure = Box<dyn Error + Send + Sync>;

struct CommandLine(Vec<String>);

impl CommandLine {
    fn run(&self) -> Result<(), Failure> {
        let args: Vec<&str> = self.0.iter().map(String::as_str).collect();
        match args.as_slice() {
            ["plan", counts, lists, count, jobs, others @ ..] => {
                let popular = popular::Popular::read(Path::new(counts), Path::new(lists))?;
                let apps = popular.first(count.parse()?, others);
                println!("{}", plan::Plan::divide(&apps, jobs.parse()?)?);
                Ok(())
            }
            ["try", lists, out, apps @ ..] if !apps.is_empty() => {
                trial::Stage::set(Path::new(lists), Path::new(out))?.open(apps)
            }
            ["report", results, out] => {
                report::Report::read(Path::new(results))?.write(Path::new(out))
            }
            ["cause", results, out, tried @ ..] => cause::Cause::pick(Path::new(results), tried)?
                .map_or(Ok(()), |cause| cause.write(Path::new(out))),
            _ => Err(
                "usage: android-app-trial plan COUNTS LISTS COUNT JOBS [SOURCE/ID...]\n\
             \x20      android-app-trial try LISTS OUT SOURCE/ID...\n\
             \x20      android-app-trial report RESULTS OUT\n\
             \x20      android-app-trial cause RESULTS.JSON OUT TRIED..."
                    .into(),
            ),
        }
    }
}

fn main() -> ExitCode {
    match CommandLine(std::env::args().skip(1).collect()).run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("android-app-trial: {failure}");
            ExitCode::FAILURE
        }
    }
}
