//! The company's Mesh CI jobs for this computer (`losos-login-bridge
//! manage`, a service from nixos/modules/company.nix).
//!
//! On the box, a workflow job with `runs-on: [losos-desktop, <computer>]`
//! waits for the joined computer of that name (the box's
//! backend/src/ci/workflow.rs, `desktop_job`). This asks for it with the
//! token joining got, through lososd on the office network, runs its steps
//! and reports the log and the result back.
//!
//! A step is one of [`ACTIONS`] and nothing else: no shell, no other
//! action. The box refuses anything else when it plans the job, and this
//! checks again before it does anything, so a box that sent something else
//! gets an error back rather than a command run as root here.

mod actions;
mod link;
mod run;

use std::{
    process::Command,
    time::{Duration, Instant},
};

use crate::{homed, join::Joined, Error, DIRECTORY_TOKEN_FILE, JOINED_FILE};

pub use actions::{parse_job, parse_step, Action, ACTIONS};
pub use link::Work;

use link::{local, BoxLink};
use run::{company_account, run, status, Ended};

/// Runs one job and reports how it ended. Whether to restart afterwards.
fn job(link: &BoxLink, joined: &Joined, work: &Work) -> bool {
    tracing::info!(id = %work.id, name = %work.name, "running a job");
    let steps = match parse_job(&work.payload) {
        Ok(steps) => steps,
        Err(why) => {
            link.report(
                &work.id,
                &format!("This computer does not run this job: {why}\n"),
                Some("error"),
            );
            return false;
        }
    };
    let timeout = Duration::from_secs(work.timeout_secs.clamp(60, 6 * 3600));
    let deadline = Instant::now() + timeout;
    let mut reboot = false;
    let mut log = String::new();
    let mut state = "success";
    for (name, action) in &steps {
        log.push_str(&format!("▶ {name}\n"));
        if link.report(&work.id, &std::mem::take(&mut log), None) {
            state = "cancelled";
            break;
        }
        let ended = match action {
            Action::Status => status(joined, &mut log),
            Action::Update => {
                let ended = run(
                    link,
                    &work.id,
                    deadline,
                    Command::new("systemctl").args(["start", "systemd-sysupdate-update.service"]),
                    &mut log,
                );
                // systemctl says only that it failed; the why is in the
                // unit's journal.
                if let Ended::Failed(_) = ended {
                    if let Ok(out) = Command::new("journalctl")
                        .args([
                            "-u",
                            "systemd-sysupdate-update.service",
                            "-n",
                            "20",
                            "--no-pager",
                            "-o",
                            "cat",
                        ])
                        .output()
                    {
                        log.push_str(&String::from_utf8_lossy(&out.stdout));
                    }
                }
                ended
            }
            Action::Reboot => {
                reboot = true;
                log.push_str("Restarting a minute after this job ends.\n");
                Ended::Done
            }
            Action::Channel(channel) => run(
                link,
                &work.id,
                deadline,
                Command::new("systemctl")
                    .arg("start")
                    .arg(format!("losos-update-channel@{channel}.service")),
                &mut log,
            ),
            Action::Lock(user) | Action::Unlock(user) => {
                let lock = matches!(action, Action::Lock(_));
                match company_account(joined, user)
                    .and_then(|()| homed::set_locked(user, lock).map_err(|e| e.message))
                {
                    Ok(()) => {
                        log.push_str(&format!(
                            "{user} is {}.\n",
                            if lock { "locked" } else { "unlocked" }
                        ));
                        Ended::Done
                    }
                    Err(e) => Ended::Failed(e),
                }
            }
        };
        match ended {
            Ended::Done => {}
            Ended::Failed(why) => {
                log.push_str(&format!("{why}\n"));
                state = "failure";
                break;
            }
            Ended::Stopped => {
                state = "cancelled";
                break;
            }
        }
    }
    link.report(&work.id, &log, Some(state));
    reboot && state == "success"
}

/// Asks the box for jobs and runs them, while this computer is joined and
/// has a token. Ends when it no longer is; the service's path unit starts
/// it again once a join writes a token.
pub fn serve() -> Result<(), Error> {
    loop {
        let Some(joined) = Joined::load(std::path::Path::new(JOINED_FILE))? else {
            return Ok(());
        };
        let token = match std::fs::read_to_string(DIRECTORY_TOKEN_FILE) {
            Ok(token) => token.trim().to_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let Some(way) = local(&joined) else {
            return Ok(());
        };
        let link = BoxLink {
            agent: way.agent()?,
            way,
            token,
        };
        match link.claim() {
            Ok(Some(work)) => {
                if job(&link, &joined, &work) {
                    tracing::info!("restarting, as the job asked");
                    let _ = Command::new("systemctl")
                        .args(["reboot", "--when=+1min"])
                        .status();
                }
            }
            // The box waited for work and had none.
            Ok(None) => {}
            Err(e) => {
                tracing::info!("asking the box for work: {}", e.message);
                std::thread::sleep(Duration::from_secs(30));
            }
        }
    }
}
