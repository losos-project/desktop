//! What is read from this machine about a problem: its unit, its journal and
//! its process's threads.

use std::fs;
use std::process::Command;

use super::Problem;

/// How many journal lines a report carries.
pub const JOURNAL_LINES: usize = 200;

/// How many of a process's threads a report lists; a browser has hundreds,
/// and the first ones are the ones that matter (the main thread is first).
const THREADS: usize = 64;

/// A unit and what systemd says of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unit {
    pub name: String,
    pub user: bool,
    /// `systemctl show`'s properties that say how it ended, as `Key=value`.
    pub state: Vec<String>,
}

/// One thread of a process that stopped answering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: u32,
    pub name: String,
    /// The kernel's one-letter state: `R` running, `S` sleeping, `D` waiting
    /// on a disk or a driver.
    pub state: char,
    /// The kernel function it sleeps in, when it sleeps: `futex_wait_queue`
    /// is a lock, `do_epoll_wait` an idle loop.
    pub waiting_in: String,
}

/// What was read about a problem before its report was written, apart, so
/// a report can be written from fixtures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Evidence {
    pub unit: Option<Unit>,
    pub threads: Vec<Thread>,
    /// The unit's journal from this boot, or the process's when it has no
    /// unit, oldest first.
    pub journal: Vec<String>,
}

/// The unit a process runs in, from its `/proc/<pid>/cgroup` text: the last
/// `.service` or `.scope` on its path, and whether that is under a user's
/// manager (`user@1000.service`).
#[must_use]
pub fn unit_of(cgroup: &str) -> Option<Unit> {
    let path = cgroup.lines().find_map(|l| l.strip_prefix("0::"))?;
    let name = path
        .rsplit('/')
        .find(|c| matches!(c.rsplit_once('.'), Some((_, "service" | "scope"))))?;
    // The manager itself is a unit too, but a process under it is in one of
    // its units, which is further along the path.
    Some(Unit {
        name: name.to_owned(),
        user: path.contains("/user@") && !name.starts_with("user@"),
        state: Vec::new(),
    })
}

/// The properties of `unit` that say how it is and how it ended.
fn unit_state(unit: &str, user: bool) -> Vec<String> {
    let mut command = Command::new("systemctl");
    if user {
        command.arg("--user");
    }
    command
        .args([
            "show",
            "--no-pager",
            "--property=ActiveState,SubState,Result,ExecMainCode,ExecMainStatus,NRestarts,ActiveEnterTimestamp,InactiveEnterTimestamp",
            "--",
            unit,
        ])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| l.split_once('=').is_some_and(|(_, v)| !v.is_empty()))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// `pid`'s threads, at most [`THREADS`], from procfs.
fn threads(pid: u32) -> Vec<Thread> {
    let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) else {
        return Vec::new();
    };
    let mut ids: Vec<u32> = tasks
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    ids.sort_unstable();
    ids.into_iter()
        .take(THREADS)
        .filter_map(|id| {
            let dir = format!("/proc/{pid}/task/{id}");
            let stat = fs::read_to_string(format!("{dir}/stat")).ok()?;
            // The name in parentheses can hold spaces and parentheses; the
            // state is the first field after the last `)`.
            let state = stat.rsplit_once(')')?.1.trim_start().chars().next()?;
            let read = |file: &str| {
                fs::read_to_string(format!("{dir}/{file}"))
                    .map(|s| s.trim().to_owned())
                    .unwrap_or_default()
            };
            let waiting_in = read("wchan");
            Some(Thread {
                id,
                name: read("comm"),
                state,
                waiting_in: if waiting_in == "0" {
                    String::new()
                } else {
                    waiting_in
                },
            })
        })
        .collect()
}

/// Reads what `problem` needs from this machine: its unit's state and
/// journal, and its process's threads.
#[must_use]
pub fn gather(problem: &Problem) -> Evidence {
    let (unit, pid) = match problem {
        Problem::Failed { unit, user } => (
            Some(Unit {
                name: unit.clone(),
                user: *user,
                state: Vec::new(),
            }),
            None,
        ),
        Problem::NotResponding { pid, .. } | Problem::Stuck { pid, .. } => (
            pid.and_then(|p| fs::read_to_string(format!("/proc/{p}/cgroup")).ok())
                .and_then(|c| unit_of(&c)),
            *pid,
        ),
    };
    let lines = format!("--lines={JOURNAL_LINES}");
    let journal = match (&unit, pid) {
        (Some(unit), _) => {
            let scope = if unit.user { "--user-unit" } else { "--unit" };
            crate::journal(&["--boot", &lines, &format!("{scope}={}", unit.name)])
        }
        (None, Some(pid)) => crate::journal(&["--boot", &lines, &format!("_PID={pid}")]),
        (None, None) => Vec::new(),
    };
    Evidence {
        unit: unit.map(|u| Unit {
            state: unit_state(&u.name, u.user),
            ..u
        }),
        // Only a process that stopped answering is worth its threads: for a
        // slow action, the thread doing it is busy by design.
        threads: match problem {
            Problem::NotResponding { pid: Some(pid), .. } => threads(*pid),
            _ => Vec::new(),
        },
        journal,
    }
}
