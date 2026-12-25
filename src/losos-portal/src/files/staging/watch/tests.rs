//! A folder's copy, watched through a real inotify.

use super::*;

/// Every change the events so far ask for.
fn drain(staging: &Staging) -> Vec<Change> {
    std::iter::from_fn(|| staging.next_changes(200u8.into()))
        .flatten()
        .collect()
}

#[test]
fn a_folders_copy_goes_back_whole() {
    let dir = std::env::temp_dir().join(format!("losos-portal-tree-{}", std::process::id()));
    let staging = Staging::at(dir.join("staging")).unwrap();
    let tree = Copy {
        local: dir.join("copy/project"),
        host: "/home/a/project".into(),
    };
    fs::create_dir_all(tree.local.join("src")).unwrap();
    fs::write(tree.local.join("src/main.rs"), "fn main() {}").unwrap();
    assert_eq!(
        staging.watch_tree(&tree).unwrap(),
        [tree.child("src".as_ref()).child("main.rs".as_ref())]
    );

    // A file saved in a folder of it.
    fs::write(tree.local.join("src/main.rs"), "fn main() { }").unwrap();
    // A new folder with a file in it.
    fs::create_dir(tree.local.join("docs")).unwrap();
    fs::write(tree.local.join("docs/README"), "hi").unwrap();
    let changes = drain(&staging);
    let host = Path::new("/home/a/project");
    assert!(changes.contains(&Change::Store(Copy {
        local: tree.local.join("src/main.rs"),
        host: host.join("src/main.rs"),
    })));
    assert!(changes.contains(&Change::Store(Copy {
        local: tree.local.join("docs/README"),
        host: host.join("docs/README"),
    })));

    // A file removed.
    fs::remove_file(tree.local.join("src/main.rs")).unwrap();
    assert_eq!(drain(&staging), [Change::Remove(host.join("src/main.rs"))]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_picked_alone_goes_back_without_its_neighbours() {
    let dir = std::env::temp_dir().join(format!("losos-portal-alone-{}", std::process::id()));
    let staging = Staging::at(dir.join("staging")).unwrap();
    let copy = Copy {
        local: dir.join("a.txt"),
        host: "/home/a/a.txt".into(),
    };
    staging.watch(copy.clone()).unwrap();
    assert_eq!(staging.next_changes(PollTimeout::ZERO), None);

    // More events than one read takes, with a neighbour's among them.
    for n in 0..200 {
        fs::write(dir.join(format!("a-neighbour-with-a-long-name-{n}")), "").unwrap();
    }
    fs::write(dir.join("a.txt.new"), "saved").unwrap();
    fs::rename(dir.join("a.txt.new"), &copy.local).unwrap();
    assert_eq!(drain(&staging), [Change::Store(copy)]);
    fs::remove_dir_all(&dir).unwrap();
}
