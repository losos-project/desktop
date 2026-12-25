//! Which of several disks the system goes on.
use super::*;

const GB: u64 = 1_000_000_000;

fn disk(name: &str, gigabytes: u64) -> Disk {
    Disk {
        name: name.into(),
        path: format!("/dev/{name}").into(),
        size: gigabytes * GB,
        model: String::new(),
        removable: false,
        rotational: name.starts_with("sd"),
        seq: 0,
    }
}

fn system(disks: Vec<Disk>) -> Result<String, String> {
    Choice::fit(disks, Smallest::bytes_of(49 * GB)).map(|c| c.system.name)
}

#[test]
fn the_system_goes_on_the_disk_that_suits_it() {
    let ok = |name: &str| Ok(name.to_owned());
    assert_eq!(system(vec![disk("sda", 64)]), ok("sda"));
    assert_eq!(
        system(vec![disk("sda", 4000), disk("nvme0n1", 256)]),
        ok("nvme0n1")
    );
    // Too small a solid-state disk leaves it to the spinning one.
    assert_eq!(
        system(vec![disk("nvme0n1", 16), disk("sda", 4000)]),
        ok("sda")
    );
    let stick = Disk {
        removable: true,
        ..disk("nvme1n1", 2000)
    };
    assert_eq!(system(vec![stick, disk("sda", 100)]), ok("sda"));
    // Of two that are the same, the first.
    assert_eq!(system(vec![disk("sda", 64), disk("sdb", 64)]), ok("sda"));
}

#[test]
fn small_disks_do_not_add_up_to_a_system() {
    assert_eq!(
        system(vec![disk("sda", 32)]).unwrap_err(),
        "sda, 32.0 GB is too small. This system needs a disk of at least 49 GB."
    );
    assert_eq!(
        system(vec![disk("sda", 32), disk("sdb", 32)]).unwrap_err(),
        "One of the disks has to be at least 49 GB, because the system itself has to fit on one. The others can be any size."
    );
}
