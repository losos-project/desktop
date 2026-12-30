//! A run, and what Settings reads about the last one.
//!
//! The timer starts a run every hour, and a run started by it goes ahead
//! only when the backups are on and the last finished one is a day old:
//! so a computer that was off, or away from the box, catches up within the
//! hour after it is back, without a run every hour. A run that cannot
//! reach the box is skipped, not failed, and the next hour tries again.

use std::fs;

use tracing::{info, warn};

use crate::{
    boxes::{self, Missing},
    config::{self, Config, Paths},
    now,
    start::Start,
    Error,
};

mod back_up;
mod changed;
mod delete;
mod due;
mod links;
mod report;
mod status;
mod upload;

use back_up::back_up;
pub use changed::{UNREACHABLE_STOP, UPLOADERS};
pub use due::{due, HOUR};
pub use links::LINKS;
pub use report::{History, Outcome, Report, NAMED_FAILURES};
pub use status::{status, Status};
pub use upload::Index;

/// Runs a backup, or with `if_due`, one when [`due`]. Returns its report,
/// or `None` when nothing ran: not due, or a run already going.
///
/// # Errors
/// When the state cannot be read or written, or no box and account are chosen.
pub fn run(paths: &Paths, if_due: bool) -> Result<Option<Report>, Error> {
    fs::create_dir_all(&paths.state)?;
    let lock = fs::File::create(paths.lock_file())?;
    if lock.try_lock().is_err() {
        info!("a backup is running already");
        return Ok(None);
    }
    let config = paths.load_config()?;
    let mut history: History = config::load(&paths.report_file())?;
    if if_due && !due(&config, &history, now()) {
        return Ok(None);
    }
    if !config.ready() {
        return Err(Error::new(
            "Choose a LosOS box and sign in to LosOS cloud or LosOS Repos first.",
        ));
    }
    let mut report = Report {
        started: now(),
        box_name: config.box_name.clone(),
        ..Report::default()
    };
    if let Err(e) = reach_and_back_up(paths, &config, &mut report, Start::by(if_due)) {
        warn!(error = %e, "backup stopped");
        report.outcome = Outcome::Failed;
        report.message = e.message;
    }
    report.finished = now();
    if report.outcome == Outcome::Done {
        history.last_done = report.finished;
    }
    history.last = Some(report.clone());
    config::save(&paths.report_file(), &history, false)?;
    info!(
        outcome = ?report.outcome,
        uploaded = report.uploaded,
        deleted = report.deleted,
        failed = report.failed,
        repos = report.repos,
        "backup finished"
    );
    Ok(Some(report))
}

fn reach_and_back_up(
    paths: &Paths,
    config: &Config,
    report: &mut Report,
    start: Start,
) -> Result<(), Error> {
    let hosts = boxes::hosts_dir();
    let (route, started) = match boxes::find(&config.box_name, &hosts) {
        Ok(route) => (route, None),
        Err(Missing::NotRouted) => match start.machine_for(&config.box_name, &hosts) {
            Ok((route, machine)) => (route, Some(machine)),
            Err(e) => {
                report.outcome = Outcome::Skipped;
                report.message = e.message;
                return Ok(());
            }
        },
        Err(Missing::NotFound(why)) => {
            info!(%why, "the box is not here");
            report.outcome = Outcome::Skipped;
            report.message = format!("{} is not on this network.", config.box_name);
            return Ok(());
        }
    };
    report.machine = route.machine.clone().unwrap_or_default();
    let result = back_up(paths, config, &route, report);
    if let Some(machine) = started {
        if let Err(e) = boxes::machine_command("stop", &machine) {
            warn!(error = %e, "cannot stop the LosOS boxes machine again");
        }
    }
    result
}
