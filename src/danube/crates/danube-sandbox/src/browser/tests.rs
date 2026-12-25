//! What the browser's sandbox shows and what it leaves writable.

use super::gpu::gpu_draws_with;
use super::*;

fn session(root: &Path) -> Session {
    Session {
        home: root.join("home"),
        runtime_dir: root.join("run"),
        wayland_display: "wayland-0".into(),
        bus_proxy: None,
        keys: None,
        adblock_state: "/var/lib/losos-adblock".into(),
        documents: None,
        read_only: vec![],
        program: vec!["/bin/danube".into()],
    }
}

fn has_dri_bind(plan: &Plan) -> bool {
    plan.ops.iter().any(|op| {
        matches!(
            op,
            Op::Bind {
                src,
                dest,
                dev: true,
                ..
            } if src == "/dev/dri" && dest == "/dev/dri"
        )
    })
}

#[test]
fn virtio_gpu_without_3d_uses_software_and_omits_dri_bind() {
    let root = std::env::temp_dir().join(format!("danube-no-3d-{}", std::process::id()));
    let dri = root.join("dri");
    std::fs::create_dir_all(&dri).unwrap();
    std::fs::write(dri.join("renderD128"), "").unwrap();

    let gpu_can_draw = gpu_draws_with(&dri, |_| Some(0));
    assert!(!gpu_can_draw);
    assert!(!has_dri_bind(&plan_with_gpu(&session(&root), gpu_can_draw)));

    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn home_holds_only_danubes_directories() {
    let root = std::env::temp_dir().join(format!("danube-plan-{}", std::process::id()));
    let session = Session {
        home: root.join("home"),
        runtime_dir: root.join("run"),
        wayland_display: "wayland-0".into(),
        bus_proxy: None,
        keys: None,
        adblock_state: "/var/lib/losos-adblock".into(),
        documents: Some(root.join("run/doc/by-app/org.losos.Danube")),
        read_only: vec![root.join("home/Pictures/page")],
        program: vec!["/bin/danube".into()],
    };
    let plan = plan(&session);
    let writable: Vec<&str> = plan
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Bind {
                dest, ro: false, ..
            } => Some(dest.as_str()),
            _ => None,
        })
        .collect();
    for path in &writable {
        let path = Path::new(path);
        assert!(
            !path.starts_with(&session.home)
                || [
                    ".local/share/danube",
                    ".cache/danube",
                    ".config/danube",
                    "Downloads"
                ]
                .iter()
                .any(|d| path == session.home.join(d)),
            "{path:?} is writable"
        );
    }
    assert!(plan.ops.contains(&Op::Tmpfs(s(&session.home))));
    assert!(plan.no_inherited_fds);
    // WebKit's page sandboxes could not be built under Landlock.
    assert!(plan.landlock.is_empty());
    // A background page's folder shows, read-only, after the home's
    // tmpfs that would hide it.
    let page = s(&session.read_only[0]);
    let tmpfs = plan
        .ops
        .iter()
        .position(|op| *op == Op::Tmpfs(s(&session.home)));
    let bound = plan
        .ops
        .iter()
        .position(|op| matches!(op, Op::Bind { src, ro: true, .. } if *src == page));
    assert!(
        bound > tmpfs,
        "{page} is not bound read-only after the home"
    );
    // Danube's documents are where an app's own are in a Flatpak.
    assert!(plan.ops.iter().any(|op| matches!(op,
        Op::Bind { src, dest, .. } if src.ends_with("by-app/org.losos.Danube") && *dest == s(&root.join("run/doc")))));
    let _ = std::fs::remove_dir_all(&root);
}
