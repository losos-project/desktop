use super::*;

struct Lists;

impl Lists {
    fn choice() -> Choice {
        Choice {
            popular: "libc6\ngimp\nvlc\nmousepad\n".into(),
            apps: "gimp gimp.desktop\nmousepad org.xfce.mousepad.desktop\nvlc vlc.desktop\n".into(),
            urls: [
                "gimp https://u/gimp_1_amd64.deb\ngimp https://u/gimp_2_amd64.deb\n\
                 mousepad https://u/mousepad_1_amd64.deb\nvlc https://u/vlc_1_amd64.deb\n"
                    .into(),
                "gimp https://f/gimp-1.x86_64.rpm\n".into(),
            ],
            makers:
                "# Their own.\nubuntu chat https://c/chat.deb\nfedora chat https://c/chat.rpm\n"
                    .into(),
        }
    }
}

#[test]
fn the_most_used_apps_of_each_system_are_divided() {
    let jobs = Lists::choice().jobs(2, 2, &[]).unwrap();
    let ubuntu = jobs.iter().filter(|job| job.system == "ubuntu");
    let ubuntu: Vec<&str> = ubuntu.map(|job| job.packages.as_str()).collect();
    assert_eq!(
        ubuntu,
        [
            "chat|-|https://c/chat.deb gimp|gimp|https://u/gimp_2_amd64.deb",
            "vlc|vlc|https://u/vlc_1_amd64.deb"
        ]
    );
    assert_eq!(jobs[2].system, "fedora");
    assert_eq!(jobs[2].number, 1);
}

#[test]
fn a_system_without_packages_is_a_fault() {
    let mut choice = Lists::choice();
    choice.urls[1].clear();
    choice.makers.clear();
    assert!(choice.jobs(2, 2, &[]).is_err());
}

#[test]
fn named_packages_are_opened_alone() {
    let choice = Lists::choice();
    let jobs = choice.jobs(2, 2, &["fedora.chat", "ubuntu.libc6"]);
    assert!(jobs.is_err(), "Ubuntu's list has no libc6");
    let jobs = choice.jobs(2, 2, &["fedora.chat"]).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].packages, "chat|-|https://c/chat.rpm");
}
