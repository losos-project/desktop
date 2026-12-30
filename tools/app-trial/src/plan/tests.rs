use super::{Hit, Plan, Popular};

#[test]
fn apps_on_one_runtime_share_a_job() {
    let hit = |id: &str, arch: &str, runtime: &str| Hit {
        app_id: id.to_owned(),
        arches: vec![arch.to_owned()],
        runtime: runtime.to_owned(),
    };
    let hits = vec![
        hit("a", "x86_64", "gnome"),
        hit("b", "x86_64", "kde"),
        hit("arm", "aarch64", "gnome"),
        hit("c", "x86_64", "gnome"),
        hit("d", "x86_64", "gnome"),
    ];
    let jobs = Plan::jobs(Popular { hits }, 3, 2);
    let apps: Vec<&str> = jobs.iter().map(|job| job.apps.as_str()).collect();
    assert_eq!(apps, ["a c", "b"]);
}
