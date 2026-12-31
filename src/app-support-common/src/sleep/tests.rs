use super::*;

/// A folder in place of the one for running programs, with a control group
/// of files in it.
struct Pc(PathBuf);

impl Pc {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("losos-sleep-{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("group")).unwrap();
        fs::write(folder.join("group/cgroup.freeze"), "0").unwrap();
        Self(folder)
    }

    fn sleep(&self) -> Sleep {
        Sleep::within(&self.0.join("run"), "windows")
    }

    fn cgroup(&self) -> Cgroup {
        Cgroup::at(&self.0.join("group"))
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_system_sleeps_until_it_is_held() {
    let pc = Pc::new("held");
    let sleep = pc.sleep();
    assert!(sleep.look().is_some());
    let unused = sleep.unused().unwrap();
    sleep.fall_asleep(&unused, &pc.cgroup()).unwrap();
    drop(unused);
    assert!(sleep.is_asleep());
    assert!(sleep.look().is_none());

    let held = sleep.hold().unwrap();
    assert!(!pc.cgroup().is_frozen());
    assert!(sleep.look().is_some());
    assert!(sleep.unused().is_none());
    drop(held);
    assert!(sleep.unused().is_some());
}

#[test]
fn two_may_hold_it_and_asking_is_no_use() {
    let pc = Pc::new("two");
    let sleep = pc.sleep();
    let (first, second) = (sleep.hold().unwrap(), sleep.hold().unwrap());
    drop(first);
    assert!(sleep.unused().is_none());
    drop(second);
    let _look = sleep.look().unwrap();
    assert!(sleep.unused().is_some());
}

#[test]
fn a_system_that_ended_in_its_sleep_is_not_asleep() {
    let pc = Pc::new("ended");
    let sleep = pc.sleep();
    let unused = sleep.unused().unwrap();
    sleep.fall_asleep(&unused, &pc.cgroup()).unwrap();
    fs::remove_dir_all(pc.cgroup().path()).unwrap();
    assert!(!sleep.is_asleep());
    sleep.wake().unwrap();
    assert!(!sleep.path("asleep").exists());
}
