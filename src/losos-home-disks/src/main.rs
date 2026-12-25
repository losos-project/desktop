//! `losos-home-disks` keeps `/home` on every disk the system was installed
//! onto (docs/layout.md). home-disks.nix runs all three:
//!
//! - `layout`, in the initrd before systemd-repart, which a factory reset has
//!   make `/home` again;
//! - `join`, once `/home` is mounted, which adds the disks it does not have,
//!   and no more of them than `layout` counted at this boot.
//!
//! `missing` says which disks are there when one is not, for the screen a PC
//! then stops at.
//!
//! `BESIDE` is a mount on the system disk: `/usr`, or `/sysusr/usr` in the
//! initrd. On a system of one disk none of them does anything.
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;
use std::{env, fs};

use losos_home_disks::{Absent, Blocks, Home, Layout, Mounts};

const USAGE: &str = "usage: losos-home-disks layout BESIDE DEFINITIONS \
                     | join BESIDE DEFINITIONS HOME | missing BESIDE";

fn run(args: &[&str]) -> Result<(), String> {
    let [verb, beside, targets @ ..] = args else {
        return Err(USAGE.into());
    };
    let sys = Path::new("/sys");
    let blocks = Blocks::new(sys);
    let mounts = fs::read_to_string("/proc/self/mountinfo").map_err(|e| e.to_string())?;
    let node = Mounts(&mounts)
        .source(beside)
        .ok_or_else(|| format!("nothing is mounted at {beside}"))?;
    let disk = blocks
        .disk_of(&node)
        .ok_or_else(|| format!("{} is on no disk", node.display()))?;
    match (*verb, targets) {
        ("layout", [definitions]) => {
            let layout = Layout {
                blocks: &blocks,
                disk: &disk,
            };
            layout.wait(Duration::from_secs(30));
            let others = layout.others().unwrap_or_else(|e| {
                eprintln!("{e}");
                Vec::new()
            });
            if !others.is_empty() {
                eprintln!("/home spans {disk} and {}", others.join(", "));
            }
            layout
                .write(&others, Path::new(definitions))
                .map_err(|e| format!("{definitions}: {e}"))
        }
        ("join", [definitions, home]) => {
            let planned = Layout::planned(Path::new(definitions));
            // Not a failure: one would keep an update from being counted good.
            let missing = Home::new(&blocks, sys)
                .missing(&disk, planned)
                .unwrap_or_else(|e| {
                    eprintln!("{e}");
                    Vec::new()
                });
            if missing.is_empty() {
                return Ok(());
            }
            // --force: what is on them is a /home from before a factory reset.
            let status = Command::new("btrfs")
                .args(["device", "add", "--force"])
                .args(&missing)
                .arg(home)
                .status()
                .map_err(|e| format!("btrfs: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("btrfs device add failed ({status})"))
            }
        }
        ("missing", []) => {
            let Some(home) = Absent::home(&blocks, &disk) else {
                return Ok(());
            };
            let show = Command::new("btrfs")
                .args(["filesystem", "show"])
                .arg(Path::new("/dev").join(home))
                .stderr(Stdio::null())
                .output()
                .map_err(|e| format!("btrfs: {e}"))?;
            if let Some(absent) = Absent::parse(&blocks, &String::from_utf8_lossy(&show.stdout)) {
                println!("{}", absent.message(&blocks));
            }
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("losos-home-disks: {e}");
            ExitCode::FAILURE
        }
    }
}
