//! `losos-home-disks` keeps `/home` on every disk the system was installed
//! onto (docs/layout.md). disk.nix runs both halves:
//!
//! - `layout`, in the initrd before systemd-repart, which a factory reset has
//!   make `/home` again;
//! - `join`, once `/home` is mounted, which adds the disks it does not have.
//!
//! `BESIDE` is a mount on the system disk: `/usr`, or `/sysusr/usr` in the
//! initrd. On a system of one disk neither does anything.
use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;
use std::{env, fs};

use losos_home_disks::{Blocks, Home, Layout, Mounts};

const USAGE: &str = "usage: losos-home-disks layout BESIDE DEFINITIONS | join BESIDE HOME";

fn run(args: &[&str]) -> Result<(), String> {
    let [verb, beside, target] = args else {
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
    match *verb {
        "layout" => {
            let layout = Layout {
                blocks: &blocks,
                disk: &disk,
            };
            layout.wait(Duration::from_secs(30));
            let others = layout.others();
            if !others.is_empty() {
                eprintln!("/home spans {disk} and {}", others.join(", "));
            }
            layout
                .write(&others, Path::new(target))
                .map_err(|e| format!("{target}: {e}"))
        }
        "join" => {
            let missing = Home::new(&blocks, sys).missing(&disk)?;
            if missing.is_empty() {
                return Ok(());
            }
            // --force: what is on them is a /home from before a factory reset.
            let status = Command::new("btrfs")
                .args(["device", "add", "--force"])
                .args(&missing)
                .arg(target)
                .status()
                .map_err(|e| format!("btrfs: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("btrfs device add failed ({status})"))
            }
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
