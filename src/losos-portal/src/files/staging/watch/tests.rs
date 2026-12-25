//! A folder's copy, watched through a real inotify.

use super::*;

/// Every change the events so far ask for.
fn drain(staging: &Staging) -> Vec<Change> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut out = Vec::new();
    loop {
        let mut poll = libc::pollfd {
            fd: staging.inotify.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd.
        if unsafe { libc::poll(&raw mut poll, 1, 200) } <= 0 {
            return out;
        }
        // SAFETY: buf is valid for writes of its length.
        let n = unsafe {
            libc::read(
                staging.inotify.as_raw_fd(),
                buf.as_mut_ptr().cast(),
                buf.len(),
            )
        };
        for (wd, mask, name) in events(&buf[..usize::try_from(n).unwrap_or(0)]) {
            out.extend(staging.changes(wd, mask, &name));
        }
    }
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
fn parses_inotify_events() {
    let head = std::mem::size_of::<libc::inotify_event>();
    let mut buf = vec![0u8; head + 16];
    buf[..4].copy_from_slice(&7i32.to_ne_bytes());
    buf[4..8].copy_from_slice(&libc::IN_CLOSE_WRITE.to_ne_bytes());
    buf[12..16].copy_from_slice(&16u32.to_ne_bytes());
    buf[head..head + 5].copy_from_slice(b"a.txt");
    assert_eq!(events(&buf), [(7, libc::IN_CLOSE_WRITE, b"a.txt".to_vec())]);
}
